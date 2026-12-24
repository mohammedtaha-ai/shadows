// One job: the file list Core answers, as the rows a tree shows.
import type { InventoryEntry } from '@/api/code'

export interface FileRow { readonly entry: InventoryEntry; readonly name: string; readonly depth: number; readonly folder: boolean }

const parentOf = (path: string) => path.includes('/') ? path.slice(0, path.lastIndexOf('/')) : ''

/** The rows visible with `open` folders open, or every match of `filter` as a flat list. Folders come before files. */
export function fileRows(entries: readonly InventoryEntry[], open: ReadonlySet<string>, filter: string): FileRow[] {
  const nameOf = (path: string) => path.slice(path.lastIndexOf('/') + 1)
  const query = filter.trim().toLowerCase()
  if (query !== '') {
    return entries.filter(entry => entry.kind === 'file' && entry.path.toLowerCase().includes(query))
      .map(entry => ({ entry, name: entry.path, depth: 0, folder: false }))
  }
  const children = new Map<string, InventoryEntry[]>()
  for (const entry of entries) {
    const parent = parentOf(entry.path)
    const siblings = children.get(parent)
    if (siblings === undefined) children.set(parent, [entry])
    else siblings.push(entry)
  }
  const rows: FileRow[] = []
  const walk = (parent: string, depth: number) => {
    const siblings = [...children.get(parent) ?? []].sort((a, b) =>
      Number(b.kind === 'directory') - Number(a.kind === 'directory') || (a.path < b.path ? -1 : 1))
    for (const entry of siblings) {
      const folder = entry.kind === 'directory'
      rows.push({ entry, name: nameOf(entry.path), depth, folder })
      if (folder && open.has(entry.path)) walk(entry.path, depth + 1)
    }
  }
  walk('', 0)
  return rows
}
