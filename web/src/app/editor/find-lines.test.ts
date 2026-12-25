import { expect, it } from 'vitest'
import type { DiffHunk } from '@/api/threads'
import { numberedLines } from '@/app/conversation'
import { findLines } from './find-lines'

const hunk = (start: number, ...lines: [op: 'context' | 'add' | 'remove', text: string][]): DiffHunk =>
  ({ path: 'orders.ts', old_start: start, new_start: start, lines: lines.map(([op, text]) => ({ op, text })) })

const written = numberedLines(hunk(10, ['context', 'const cart = read()'], ['remove', 'let sum = 1'], ['add', 'let sum = 0'], ['context', '}']))
const [cart, before, sum, bracket] = written as [typeof written[0], typeof written[0], typeof written[0], typeof written[0]]

it('finds lines where they stood, also when they are no longer new', () => {
  const now = [hunk(10, ['context', 'const cart = read()'], ['context', 'let sum = 0'], ['add', 'let tax = 2'])]
  expect(findLines(now, [sum])).toMatchObject({ hunk: 0, from: 1, to: 1, moved: false })
})

it('follows lines that moved, with the number they have now', () => {
  const now = [hunk(2, ['add', 'import tax']), hunk(20, ['context', 'const cart = read()'], ['remove', 'let sum = 1'], ['add', 'let sum = 0'])]
  const found = findLines(now, [cart, before, sum])
  expect(found).toMatchObject({ hunk: 1, from: 0, to: 2, moved: true })
  expect(found!.lines.at(-1)!.next).toBe(21)
})

it.each([
  ['the text changed', [hunk(10, ['context', 'const cart = read()'], ['add', 'let sum = 0.0'])], [sum]],
  ['the line was taken out', [hunk(11, ['remove', 'let sum = 0'])], [sum]],
  ['two other places read the same', [hunk(30, ['add', 'let sum = 0'], ['add', 'let sum = 0'])], [sum]],
  ['only a bracket reads the same elsewhere', [hunk(30, ['context', '}'])], [bracket]],
  ['nothing differs any more', [], [sum]],
] as const)('answers that the lines are gone when %s', (_, now, lines) => {
  expect(findLines(now, lines)).toBeNull()
})
