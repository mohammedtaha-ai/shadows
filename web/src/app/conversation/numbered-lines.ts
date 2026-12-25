// One job: the number each line of a hunk has in the file before the change and after it.

import type { DiffHunk } from '@/api/threads'

/** `null` on the side where the line does not stand, or when its hunk has no start. */
export interface NumberedLine {
  readonly op: DiffHunk['lines'][number]['op']
  readonly text: string
  readonly old: number | null
  readonly next: number | null
}

export function numberedLines(hunk: DiffHunk): NumberedLine[] {
  let oldAt = hunk.old_start ?? null
  let newAt = hunk.new_start ?? null
  return hunk.lines.map(({ op, text }) => {
    const old = op === 'add' ? null : oldAt
    const next = op === 'remove' ? null : newAt
    if (oldAt !== null && op !== 'add') oldAt += 1
    if (newAt !== null && op !== 'remove') newAt += 1
    return { op, text, old, next }
  })
}
