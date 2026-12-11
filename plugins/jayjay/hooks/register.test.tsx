import type { On } from 'claude-code'
import { expect, test, type Engine } from 'claude-code/testing'

import { openUrl } from './workspace'

const PANE = {
  plugin: 'jayjay',
  component: 'Pane',
  requestId: 'session',
  props: {
    title: 'Session workspaces',
    isFocused: false,
    bodyColumns: 80,
    placement: 'dock',
    scroll: { offset: 0, bodyRows: 20 },
    view: {},
  },
} as const

const WORKSPACES: Record<string, string> = {
  '/src/repo/.jj/repo': [
    '["alpha","/src/alpha","ny","nmrnwq","2 hours ago",1,"Alpha work\\twith a tab"]',
    '["beta","/src/beta","xx","nuysrq","now",0,""]',
    '["default","/src/repo","yw","rlylpy","8 minutes ago",7,"Main"]',
    '["old","","qq","qqqqqq","1 year ago",0,""]',
    '',
  ].join('\n'),
  '/src/solo/.jj/repo': '["default","/src/solo","k","xqvmwpz","3 days ago",2,"Solo"]\n',
}
const SECONDARY: Record<string, string> = { '/src/alpha/.jj/repo': '../../repo/.jj/repo', '/src/beta/.jj/repo': '../../repo/.jj/repo' }
const JJ_ROOTS = ['/src/repo', '/src/alpha', '/src/beta', '/src/solo']

type Disk = { stats: Map<string, number>; runs: (readonly string[])[]; opens: number; written: string[] }

function engine(on: On, writes: (disk: Disk, command: string) => void = () => {}): Disk {
  const disk: Disk = { stats: new Map(JJ_ROOTS.map(root => [`${root}/.jj/working_copy/checkout`, 1])), runs: [], opens: 0, written: [] }
  on('session.cwd', () => ({ value: '/src/repo' }))
  on('fs.exists', (_, e) => ({
    value: e.path === '/src/lib/.git' || JJ_ROOTS.some(root => e.path === `${root}/.jj`) || (e.path.startsWith('/src/') && !e.path.includes('/.')),
  }))
  on('fs.stat', (_, e) => {
    if (e.path.endsWith('/.jj/repo')) return { value: { kind: e.path in SECONDARY ? 'file' : 'dir', size: 1, mtimeMs: 1, isLink: false, version: 1 } }
    const mtimeMs = disk.stats.get(e.path)
    if (mtimeMs === undefined) throw new Error(`stat ${e.path} failed: ENOENT`)

    return { value: { kind: 'file', size: 1, mtimeMs, isLink: false, version: mtimeMs } }
  })
  on('fs.read', (_, e) => ({ value: SECONDARY[e.path] ?? '' }))
  on('process.run', (_, e) => {
    disk.runs.push(e.argv)
    const root = e.argv[e.argv.indexOf('-R') + 1] ?? ''
    const store = root in { '/src/alpha': 1, '/src/beta': 1 } ? '/src/repo/.jj/repo' : `${root}/.jj/repo`
    const stdout = e.argv[0] === 'jayjay' ? disk.written.join('\n') : (WORKSPACES[store] ?? '')

    return { value: { exitCode: 0, stdout, stderr: '', isStdoutTruncated: false, isStderrTruncated: false } }
  })
  on('ui.open', () => {
    disk.opens++
    return { value: { isPlaced: true } }
  })
  on('command.register', () => ({ value: { command: 'jayjay-session' } }))
  on('tool.call', (_, e) => {
    if (e.tool === 'Bash') writes(disk, e.command)
    return e.tool === 'Edit' && e.file_path.endsWith('missing.rs') ? { result: {}, isError: true } : { result: {} }
  })

  return disk
}

async function run($: Engine, args: string): Promise<string> {
  const ran = await $.command.run({ command: 'jayjay-session', args, origin: { kind: 'composer' }, presentation: { isFullscreen: false, columns: 80 } })

  return ran.text ?? ''
}

async function settle($: Engine) {
  for (let tries = 0; tries < 10; tries++) {
    const ui = await $.ui.mount({ ...PANE, surface: 'terminal' })
    await ui.unmount()
  }
}

test('reads, failed edits, git-only repos and commands that leave jj untouched list nothing', async ($, on) => {
  const disk = engine(on)

  await $.tool.call({ tool: 'Read', file_path: '/src/repo/README.md' })
  await $.tool.call({ tool: 'Bash', command: 'cd /src/alpha && ls' })
  await $.tool.call({ tool: 'Bash', command: 'jj -R /src/solo log' })
  await $.tool.call({ tool: 'Bash', command: 'echo hi > /src/repo/notes.txt' })
  await $.tool.call({ tool: 'Edit', file_path: '/src/repo/missing.rs', old_string: 'a', new_string: 'b' })
  await $.tool.call({ tool: 'Edit', file_path: '/src/lib/main.rs', old_string: 'a', new_string: 'b' })

  await settle($)
  expect(disk.opens).toBe(0)
  expect(await run($, '')).toBe('No workspaces changed yet.')
  expect(disk.runs.every(argv => argv[0] === 'jayjay' || argv[1] === '--ignore-working-copy')).toBe(true)
})

test('a changed workspace shows its repository with every workspace, changed ones first and numbered across groups', async ($, on) => {
  const disk = engine(on, (disk, command) => {
    if (command.includes('describe')) disk.stats.set('/src/beta/.jj/working_copy/checkout', 2)
  })

  await $.tool.call({ tool: 'Bash', command: 'ls' })
  await settle($)
  await $.tool.call({ tool: 'Write', file_path: '/src/solo/notes.txt', content: 'hi' })
  await $.tool.call({ tool: 'Bash', command: 'jj -R /src/beta describe -m "Beta"' })

  await settle($)
  expect(disk.opens).toBe(1)
  expect(await run($, '')).toBe(
    [
      'repo',
      `  1. ✓ beta: xxnuysrq  (no description) · now  ${openUrl('/src/beta')}`,
      `  2.   alpha: nynmrnwq  Alpha work\twith a tab · 2 hours ago · 1 file  ${openUrl('/src/alpha')}`,
      `  3.   default: ywrlylpy  Main · 8 minutes ago · 7 files  ${openUrl('/src/repo')}`,
      'solo',
      `  4. ✓ default: kxqvmwpz  Solo · 3 days ago · 2 files  ${openUrl('/src/solo')}`,
    ].join('\n'),
  )

  await run($, '3')
  expect(disk.runs.at(-1)).toEqual(['open', openUrl('/src/repo')])
})

test('a command that only writes files lists the workspaces the jayjay CLI reports', async ($, on) => {
  const disk = engine(on, (disk, command) => {
    if (command.includes('sed')) disk.written = ['/src/alpha']
  })

  await $.tool.call({ tool: 'Bash', command: 'sed -i s/a/b/ /src/alpha/a.md' })

  await settle($)
  expect(disk.runs).toContainEqual(['jayjay', 'workspace', 'changed', '--since', expect.any(String), '--repo', '/src/repo'])
  expect(await run($, '')).toContain('1. ✓ alpha')
})

test('two changed workspaces of one repository form one group', async ($, on) => {
  engine(on)

  await $.tool.call({ tool: 'Write', file_path: '/src/alpha/a.md', content: 'x' })
  await $.tool.call({ tool: 'Edit', file_path: '/src/repo/b.md', old_string: 'a', new_string: 'b' })

  await settle($)
  expect(await run($, '')).toBe(
    [
      'repo',
      `  1. ✓ default: ywrlylpy  Main · 8 minutes ago · 7 files  ${openUrl('/src/repo')}`,
      `  2. ✓ alpha: nynmrnwq  Alpha work\twith a tab · 2 hours ago · 1 file  ${openUrl('/src/alpha')}`,
      `  3.   beta: xxnuysrq  (no description) · now  ${openUrl('/src/beta')}`,
    ].join('\n'),
  )
  for (const surface of ['terminal', 'desktop'] as const) {
    const ui = await $.ui.mount({ ...PANE, surface })
    expect((await ui.findAll({ type: 'Button' })).map(row => row.text)).toEqual([
      expect.stringContaining('default'),
      expect.stringContaining('alpha'),
      expect.stringContaining('beta'),
    ])
    await ui.unmount()
  }
})

test('with autoOpenPanel off the panel stays closed', { options: { autoOpenPanel: false } }, async ($, on) => {
  const disk = engine(on)

  await $.tool.call({ tool: 'Write', file_path: '/src/solo/new.md', content: 'x' })

  await settle($)
  expect(disk.opens).toBe(0)
  expect(await run($, '')).toContain('✓ default')
})

test('a kept list drops workspaces that are gone', async ($, on) => {
  engine(on)
  on('state.get', () => ({
    value: { value: { shape: 'workspaces-4', value: [{ root: '/gone/repo' }, { root: '/src/solo' }] }, version: 1 },
  }))

  expect(await run($, '')).toBe(`solo\n  1. ✓ default: kxqvmwpz  Solo · 3 days ago · 2 files  ${openUrl('/src/solo')}`)
})

test('the open link encodes the path and asks for the workspace history', () => {
  expect(openUrl('/Users/me/my repo')).toBe('jayjay://open?path=%2FUsers%2Fme%2Fmy%20repo&revset=%3A%3A%40')
})
