import type { EngineInterface } from 'claude-code'

import { displayName, parseWorkspaces, resolvePath, type JjWorkspace } from './workspace'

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

export type Row = JjWorkspace & { isChanged: boolean }
export type Group = { name: string; rows: Row[] }

export async function workspacesOf($: EngineInterface, root: string): Promise<JjWorkspace[]> {
  // --at-op @ fails on divergent operation heads where jj would otherwise record an operation that reconciles them.
  const argv = ['jj', '--ignore-working-copy', '--at-op', '@', '--color', 'never', '-R', root, 'workspace', 'list', '-T', TEMPLATE]

  return $.process
    .run(argv, { timeoutMs: 5000 })
    .then(ran => (ran.exitCode === 0 ? parseWorkspaces(ran.stdout).filter(one => one.root !== '') : []))
    .catch(() => [])
}

async function storeOf($: EngineInterface, root: string): Promise<string> {
  const store = `${root}/.jj/repo`
  const stat = await $.fs.stat(store).catch(() => undefined)

  return stat?.kind === 'file' ? resolvePath(`${root}/.jj`, (await $.fs.read(store)).trim()) : store
}

export async function groups($: EngineInterface, changedRoots: readonly string[]): Promise<Group[]> {
  const byStore = new Map<string, string[]>()
  for (const root of changedRoots) {
    const store = await storeOf($, root)
    byStore.set(store, [...(byStore.get(store) ?? []), root])
  }

  return Promise.all(
    [...byStore.values()].map(async changed => {
      const first = changed[0] ?? ''
      const known = await workspacesOf($, first)
      const others = known.filter(one => !changed.includes(one.root))
      const present = await Promise.all(others.map(one => $.fs.exists(one.root).catch(() => false)))
      const rows = [
        ...changed.map(root => ({ ...(known.find(one => one.root === root) ?? { ...UNLISTED, name: displayName(root), root }), isChanged: true })),
        ...others.filter((_, index) => present[index]).map(one => ({ ...one, isChanged: false })),
      ]
      const main = known.find(one => one.name === 'default') ?? known[0]

      return { name: displayName(main?.root ?? first), rows }
    }),
  )
}
