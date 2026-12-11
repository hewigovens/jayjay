import type { EngineInterface } from 'claude-code'

import { workspacesOf } from './listing'
import { findRoot } from './workspace'

const repos = new Map<string, string>()
let supportsChanged: boolean | undefined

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
  supportsChanged = undefined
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
  const command = ['jayjay', 'workspace', 'changed']
  if (supportsChanged === undefined) {
    const probe = await $.process.run([...command, '--help'], { timeoutMs: 5000 }).catch(() => undefined)
    if (probe?.exitCode === 0) supportsChanged = true
    else if (probe?.stderr.includes('unrecognized subcommand')) supportsChanged = false
  }
  if (!supportsChanged) return []
  const ran = await $.process.run([...command, '--since', String(since), '--repo', root], { timeoutMs: 5000 }).catch(() => undefined)

  return ran?.exitCode === 0 ? ran.stdout.split('\n').filter(line => line !== '') : []
}

export async function watchBash($: EngineInterface): Promise<() => Promise<string[]>> {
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
