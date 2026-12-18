import { atom, read, update } from 'claude-code'
import type { EngineInterface, Register } from 'claude-code'

import { listingPane, listingText } from './view'
import { displayName, findRoot, openUrl, parentDir, parseWorkspaces, resolvePath, type Group, type JjWorkspace } from './workspace'

// The plugin directory's scan follows $ only into functions declared in this file, so every call on $ lives here.
const PANE = 'session'
const PANE_OPEN = { id: PANE, title: 'Session workspaces' }
const COMMAND = 'jayjay-session'
const FIELDS = [
  'name',
  'if(root, root, "")',
  'target.change_id().shortest(8).prefix()',
  'target.change_id().shortest(8).rest()',
  'target.committer().timestamp().ago()',
  'target.diff().files().len()',
  'target.description().first_line()',
]
const TEMPLATE = `"[" ++ ${FIELDS.map(field => `json(${field})`).join(' ++ "," ++ ')} ++ "]\\n"`
const UNLISTED = { prefix: '', rest: '', ago: '', files: 0, subject: '' }

const workspaces = atom({ plugin: 'jayjay', key: 'workspaces' } as const, [], { shape: 'workspaces-4' })
const repos = new Map<string, string>()
let supportsChanged: boolean | undefined

async function changedRoots($: EngineInterface): Promise<string[]> {
  const roots = (await read($, workspaces)).map(one => one.root)
  const kept = await Promise.all(roots.map(root => $.fs.exists(root).catch(() => false)))

  return roots.filter((_, index) => kept[index])
}

async function markChanged($: EngineInterface, roots: readonly string[]): Promise<{ isFirst: boolean }> {
  let isFirst = false
  await update(
    $,
    workspaces,
    list => {
      isFirst = list.length === 0
      return [...roots.map(root => ({ root })), ...list.filter(one => !roots.includes(one.root))]
    },
    { lasts: 'transcript' },
  )

  return { isFirst }
}

function rootOf($: EngineInterface, path: string): Promise<string | undefined> {
  return findRoot(path, candidate => $.fs.exists(candidate)).catch(() => undefined)
}

async function workspacesOf($: EngineInterface, root: string): Promise<JjWorkspace[]> {
  // --at-op @ fails on divergent operation heads where jj would otherwise record an operation that reconciles them.
  return $.process.run(
    ['jj', '--ignore-working-copy', '--at-op', '@', '--color', 'never', '-R', root, 'workspace', 'list', '-T', TEMPLATE],
    { timeoutMs: 5000 },
  )
    .then(ran => (ran.exitCode === 0 ? parseWorkspaces(ran.stdout).filter(one => one.root !== '') : []))
    .catch(() => [])
}

async function learn($: EngineInterface, root: string) {
  for (const one of await workspacesOf($, root)) repos.set(one.root, root)
}

async function track($: EngineInterface, roots: readonly string[]) {
  for (const root of roots) {
    if (repos.has(root)) continue
    repos.set(root, root)
    await learn($, root)
  }
}

// jj rewrites the checkout file whenever an operation moves this workspace's @, a snapshot of changed files included.
function stamps($: EngineInterface, roots: readonly string[]): Promise<string[]> {
  return Promise.all(
    roots.map(async root => {
      const stat = await $.fs.stat(`${root}/.jj/working_copy/checkout`).catch(() => undefined)

      return stat ? `${stat.mtimeMs}:${stat.size}` : '-'
    }),
  )
}

async function writtenSince($: EngineInterface, root: string, since: number): Promise<string[]> {
  if (supportsChanged === undefined) {
    const probe = await $.process.run(['jayjay', 'workspace', 'changed', '--help'], { timeoutMs: 5000 }).catch(() => undefined)
    if (probe?.exitCode === 0) supportsChanged = true
    else if (probe?.stderr.includes('unrecognized subcommand')) supportsChanged = false
  }
  if (!supportsChanged) return []
  const ran = await $.process.run(['jayjay', 'workspace', 'changed', '--since', String(since), '--repo', root], { timeoutMs: 5000 }).catch(() => undefined)

  return ran?.exitCode === 0 ? ran.stdout.split('\n').filter(line => line !== '') : []
}

async function watchBash($: EngineInterface): Promise<() => Promise<string[]>> {
  const here = await rootOf($, await $.session.cwd())
  if (here !== undefined && !repos.has(here)) void track($, [here]).catch(() => undefined)
  const roots = [...repos.keys()]
  const before = await stamps($, roots)
  const started = Date.now()

  return async () => {
    const after = await stamps($, roots)
    const moved = roots.filter((_, index) => after[index] !== before[index])
    const written = await Promise.all([...new Set(repos.values())].map(root => writtenSince($, root, started)))
    if (here !== undefined) await learn($, here)

    return [...new Set([...moved, ...written.flat()])]
  }
}

async function storeOf($: EngineInterface, root: string): Promise<string> {
  const store = `${root}/.jj/repo`
  const stat = await $.fs.stat(store).catch(() => undefined)

  return stat?.kind === 'file' ? resolvePath(`${root}/.jj`, (await $.fs.read(store)).trim()) : store
}

async function groups($: EngineInterface, changed: readonly string[]): Promise<Group[]> {
  const byStore = new Map<string, string[]>()
  for (const root of changed) {
    const store = await storeOf($, root)
    byStore.set(store, [...(byStore.get(store) ?? []), root])
  }

  return Promise.all(
    [...byStore.values()].map(async roots => {
      const first = roots[0] ?? ''
      const known = await workspacesOf($, first)
      const others = known.filter(one => !roots.includes(one.root))
      const present = await Promise.all(others.map(one => $.fs.exists(one.root).catch(() => false)))
      const rows = [
        ...roots.map(root => ({ ...(known.find(one => one.root === root) ?? { ...UNLISTED, name: displayName(root), root }), isChanged: true })),
        ...others.filter((_, index) => present[index]).map(one => ({ ...one, isChanged: false })),
      ]
      const main = known.find(one => one.name === 'default') ?? known[0]

      return { name: displayName(main?.root ?? first), rows }
    }),
  )
}

async function openInJayJay($: EngineInterface, root: string): Promise<string> {
  const ran = await $.process.run(['open', openUrl(root)]).catch(() => undefined)
  const outcome = ran?.exitCode === 0 ? `Opened ${displayName(root)} in JayJay` : `Could not open ${root} in JayJay`
  $.ui.toast(outcome)

  return outcome
}

function showPane($: EngineInterface) {
  void $.ui.open(PANE_OPEN).catch(() => undefined)
}

async function note($: EngineInterface, roots: readonly string[], autoOpen: boolean) {
  if (roots.length === 0) return
  const { isFirst } = await markChanged($, roots)
  await track($, roots)
  if (isFirst && autoOpen) showPane($)
}

export const register: Register = (on, options) => {
  const autoOpen = options.autoOpenPanel === true

  on('session.start', async ($, e, next) => {
    await $.command.register({
      name: COMMAND,
      description: 'List the jj workspaces this session changed, with their repositories\' other workspaces; with N, open row N in JayJay',
    })
    const roots = await changedRoots($)
    void rootOf($, await $.session.cwd())
      .then(here => track($, here === undefined ? roots : [here, ...roots]))
      .catch(() => undefined)
    if (e.isInteractive && autoOpen && roots.length > 0) showPane($)

    return next(e)
  })

  on('session.end', ($, e, next) => {
    repos.clear()
    supportsChanged = undefined

    return next(e)
  })

  on('tool.call', async ($, e, next) => {
    if (e.tool === 'Bash') {
      const changed = await watchBash($)
      const ran = await next(e)
      void changed()
        .then(roots => note($, roots, autoOpen))
        .catch(() => undefined)

      return ran
    }
    const path = e.tool === 'Edit' || e.tool === 'Write' ? e.file_path : e.tool === 'NotebookEdit' ? e.notebook_path : undefined
    const ran = await next(e)
    if (path !== undefined && ran.deny === undefined && !ran.isError) {
      void rootOf($, parentDir(path))
        .then(root => (root === undefined ? undefined : note($, [root], autoOpen)))
        .catch(() => undefined)
    }

    return ran
  }).catch(($, e, next) => next(e))

  on('command.run', { command: COMMAND }, async ($, e) => {
    const listed = await groups($, await changedRoots($))
    const picked = listed.flatMap(group => group.rows)[Number.parseInt(e.args.trim(), 10) - 1]
    if (picked) return { text: await openInJayJay($, picked.root) }
    showPane($)

    return { text: listingText(listed) }
  })

  on('ui.render', { component: 'Pane', requestId: PANE }, async ($, e) =>
    listingPane($.ui.resolve(e), await groups($, await changedRoots($)), root => void openInJayJay($, root)),
  )
}
