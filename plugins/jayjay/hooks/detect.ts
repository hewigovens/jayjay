import type { EngineInterface } from 'claude-code'

import { workspacesOf } from './listing'
import { findRoot } from './workspace'

const repos = new Map<string, string>()

export function rootOf($: EngineInterface, path: string): Promise<string | undefined> {
  return findRoot(path, candidate => $.fs.exists(candidate)).catch(() => undefined)
}

async function learn($: EngineInterface, root: string) {
  for (const one of await workspacesOf($, root)) repos.set(one.root, root)
}

export async function track($: EngineInterface, roots: readonly string[]) {
  for (const root of roots) {
    if (repos.has(root)) continue
    repos.set(root, root)
    await learn($, root)
  }
}

export function forget() {
  repos.clear()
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

export async function watchBash($: EngineInterface): Promise<() => Promise<string[]>> {
  const here = await rootOf($, await $.session.cwd())
  if (here !== undefined && !repos.has(here)) void track($, [here]).catch(() => undefined)
  const roots = [...repos.keys()]
  const before = await stamps($, roots)

  return async () => {
    const after = await stamps($, roots)
    if (here !== undefined) await learn($, here)

    return roots.filter((_, index) => after[index] !== before[index])
  }
}
