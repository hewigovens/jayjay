export type JjWorkspace = { name: string; root: string; prefix: string; rest: string; ago: string; files: number; subject: string }
export type Row = JjWorkspace & { isChanged: boolean }
export type Group = { name: string; rows: Row[] }

export function resolvePath(base: string, path: string): string {
  const kept: string[] = []
  for (const part of (path.startsWith('/') ? path : `${base}/${path}`).split('/')) {
    if (part === '..') kept.pop()
    else if (part !== '' && part !== '.') kept.push(part)
  }

  return `/${kept.join('/')}`
}

export function parentDir(path: string): string {
  return path.slice(0, path.lastIndexOf('/')) || '/'
}

export function displayName(root: string): string {
  return root.slice(root.lastIndexOf('/') + 1) || root
}

export async function findRoot(path: string, exists: (path: string) => Promise<boolean>): Promise<string | undefined> {
  for (let dir = path; ; dir = parentDir(dir)) {
    if (await exists(`${dir === '/' ? '' : dir}/.jj`)) return dir
    if (dir === '/') return undefined
  }
}

export function parseWorkspaces(stdout: string): JjWorkspace[] {
  return stdout
    .split('\n')
    .filter(line => line !== '')
    .map(line => {
      const [name, root, prefix, rest, ago, files, subject] = JSON.parse(line) as [string, string, string, string, string, number, string]
      return { name, root, prefix, rest, ago, files, subject }
    })
}

export function openUrl(root: string): string {
  return `jayjay://open?path=${encodeURIComponent(root)}&revset=${encodeURIComponent('::@')}`
}
