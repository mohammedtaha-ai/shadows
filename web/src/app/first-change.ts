// One job: the line where an edit begins, in the file as the edit left it.
import type { DiffHunk } from '@/api/threads'

/** Undefined when nothing says where the hunks stand. */
export function firstChange(diff: readonly DiffHunk[] | null): number | undefined {
  const hunk = diff?.[0]
  const start = hunk?.new_start ?? null
  if (hunk === undefined || start === null) return undefined
  const before = hunk.lines.findIndex(line => line.op !== 'context')
  return start + Math.max(0, before)
}
