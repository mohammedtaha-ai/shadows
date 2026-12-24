// One job: the files a conversation's tool calls edited, one entry a file.
import type { DiffHunk, ThreadEntry } from '@/api/threads'
import type { FileEdits } from './session-edits'

export function editsOf(entries: readonly ThreadEntry[]): FileEdits[] {
  const files = new Map<string, { added: number; removed: number; diff: DiffHunk[] }>()
  for (const entry of entries) {
    if (entry.kind !== 'ToolCall' || entry.card === null) continue
    const card = entry.card as { status?: unknown; diff?: DiffHunk[] | null }
    if (card.status !== 'completed' || !Array.isArray(card.diff)) continue
    for (const hunk of card.diff) {
      const file = files.get(hunk.path) ?? { added: 0, removed: 0, diff: [] }
      for (const line of hunk.lines) {
        if (line.op === 'add') file.added += 1
        else if (line.op === 'remove') file.removed += 1
      }
      file.diff.push(hunk)
      files.set(hunk.path, file)
    }
  }
  return [...files].map(([path, file]) => ({ path, ...file }))
}
