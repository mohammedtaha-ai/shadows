// One job: the lines that differ between two texts, as the hunks a diff draws.
//
// Core compares a saved file with the last commit. This compares what is on the page and not saved,
// which Core never saw.

import type { DiffHunk } from '@/api/threads'

type Line = DiffHunk['lines'][number]

/** Unchanged lines shown around a change. */
const AROUND = 3
/** The largest table two changed stretches are matched in; past it all of one goes and all of the other comes. */
const TABLE = 4_000_000

const linesOf = (text: string) => {
  const lines = text.split('\n')
  // The end of the last line starts no line of its own.
  if (lines.at(-1) === '') lines.pop()
  return lines
}

/** The changed middle, line by line, keeping the longest run of lines both hold. */
function between(before: readonly string[], after: readonly string[]): Line[] {
  const all = (op: Line['op'], lines: readonly string[]) => lines.map(text => ({ op, text }))
  const [n, m] = [before.length, after.length]
  if (n === 0 || m === 0 || n * m > TABLE) return [...all('remove', before), ...all('add', after)]
  const wide = m + 1
  const longest = new Uint32Array((n + 1) * wide)
  for (let i = n - 1; i >= 0; i -= 1) {
    for (let j = m - 1; j >= 0; j -= 1) {
      longest[i * wide + j] = before[i] === after[j]
        ? longest[(i + 1) * wide + j + 1]! + 1
        : Math.max(longest[(i + 1) * wide + j]!, longest[i * wide + j + 1]!)
    }
  }
  const lines: Line[] = []
  let [i, j] = [0, 0]
  while (i < n && j < m) {
    if (before[i] === after[j]) { lines.push({ op: 'context', text: before[i]! }); i += 1; j += 1 }
    else if (longest[(i + 1) * wide + j]! >= longest[i * wide + j + 1]!) { lines.push({ op: 'remove', text: before[i]! }); i += 1 }
    else { lines.push({ op: 'add', text: after[j]! }); j += 1 }
  }
  return [...lines, ...all('remove', before.slice(i)), ...all('add', after.slice(j))]
}

/** What turns `before` into `after`; nothing when their lines are the same. */
export function lineChanges(path: string, before: string, after: string): DiffHunk[] {
  const [old, now] = [linesOf(before), linesOf(after)]
  let head = 0
  while (head < old.length && head < now.length && old[head] === now[head]) head += 1
  let tail = 0
  while (tail < old.length - head && tail < now.length - head && old[old.length - 1 - tail] === now[now.length - 1 - tail]) tail += 1
  const middle = between(old.slice(head, old.length - tail), now.slice(head, now.length - tail))
  if (middle.length === 0) return []

  const context = (from: number, to: number): Line[] => old.slice(from, to).map(text => ({ op: 'context', text }))
  const first = Math.max(0, head - AROUND)
  const lines = [...context(first, head), ...middle, ...context(old.length - tail, Math.min(old.length, old.length - tail + AROUND))]

  const hunks: { path: string; old_start: number; new_start: number; lines: Line[] }[] = []
  let [oldAt, newAt] = [first + 1, first + 1]
  let [quiet, drawing] = [0, false]
  for (const [index, line] of lines.entries()) {
    const near = quiet < AROUND || lines.slice(index, index + AROUND + 1).some(one => one.op !== 'context')
    if (near && drawing) hunks.at(-1)!.lines.push(line)
    else if (near) hunks.push({ path, old_start: oldAt, new_start: newAt, lines: [line] })
    drawing = near
    quiet = line.op === 'context' ? quiet + 1 : 0
    if (line.op !== 'add') oldAt += 1
    if (line.op !== 'remove') newAt += 1
  }
  return hunks
}
