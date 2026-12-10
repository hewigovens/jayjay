import { atom, read, update } from 'claude-code'
import type { EngineInterface } from 'claude-code'

const workspaces = atom({ plugin: 'jayjay', key: 'workspaces' } as const, [], { shape: 'workspaces-4' })

export async function changedRoots($: EngineInterface): Promise<string[]> {
  const roots = (await read($, workspaces)).map(one => one.root)
  const kept = await Promise.all(roots.map(root => $.fs.exists(root).catch(() => false)))

  return roots.filter((_, index) => kept[index])
}

export async function markChanged($: EngineInterface, roots: readonly string[]): Promise<{ isFirst: boolean }> {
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
