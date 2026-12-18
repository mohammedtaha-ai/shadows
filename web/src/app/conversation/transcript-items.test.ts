import { expect, it } from 'vitest'
import type { Row, ToolStep } from './activity-rows'
import { CHUNK, itemCovering, LARGE_RUN, transcriptItems, type TranscriptItem, type TurnBlock } from './transcript-items'

const step = (n: number): ToolStep => ({
  key: `s${n}`, callId: `c${n}`, ordinal: n, tool: 'Read', kind: 'read', title: `Read ${n}`, sentence: null,
  target: null, lines: null, status: 'completed', added: null, removed: null, diff: null, error: null,
  startedAt: null, finishedAt: null,
})
const run = (from: number, to: number): Row => ({
  kind: 'tools', key: `tools-${from}`, steps: Array.from({ length: to - from + 1 }, (_, i) => step(from + i)),
})
const box = (rows: Row[], tools: number, live = false): TurnBlock => ({
  kind: 'turn', key: `turn-${rows[0] && rows[0].kind === 'tools' ? rows[0].key : 'x'}`, inside: rows,
  ordinals: rows.flatMap((row) => (row.kind === 'tools' ? row.steps.map((s) => s.ordinal ?? -1) : [])),
  summary: { notices: [], tools }, live,
})
const extra = (key: string): TranscriptItem => ({ key, type: 'extra', ordinals: [], node: null })

it('keeps one item for a box until it is both large and open', () => {
  const block = box([run(1, 90)], 90)
  expect(transcriptItems([block], [], { isOpen: () => false }).map((item) => item.type)).toEqual(['turn'])
  const small = box([run(1, LARGE_RUN)], LARGE_RUN)
  expect(transcriptItems([small], [], { isOpen: () => true }).map((item) => item.type)).toEqual(['turn'])
})

it('a 350-tool run opens as its header and parts of 25, the last part closing the frame', () => {
  const block = box([run(1, 350)], 350)
  const items = transcriptItems([block], [extra('tail')], { isOpen: () => true })
  expect(items[0]?.type).toBe('turn-head')
  const members = items.filter((item) => item.type === 'turn-member')
  expect(members).toHaveLength(Math.ceil(350 / CHUNK))
  expect(members.every((item) => item.steps !== null && item.steps.length <= CHUNK)).toBe(true)
  expect(members.map((item) => item.last)).toEqual(members.map((_, i) => i === members.length - 1))
  expect(new Set(items.map((item) => item.key)).size).toBe(items.length)
  expect(items.at(-1)?.key).toBe('tail')
})

it('finds the narrowest item holding an ordinal, the member before its header', () => {
  const items = transcriptItems([box([run(1, 90)], 90)], [], { isOpen: () => true })
  const at = itemCovering(items, 60)
  expect(items[at]?.type).toBe('turn-member')
  expect(items[at]?.ordinals).toContain(60)
  expect(itemCovering(items, 999)).toBe(-1)
})

it('keeps the leading and trailing extras around the blocks in order', () => {
  const items = transcriptItems([], [extra('b')], { lead: [extra('a')] })
  expect(items.map((item) => item.key)).toEqual(['a', 'b'])
})
