// One job: the transcript as the list of measured items it draws — one per logical block, plus the
// rows around them — each with a key that survives a prepend, a recycle and a resize.

import type { ReactNode } from 'react'
import type { Row, ToolStep } from './activity-rows'
import type { Block } from './turn-blocks'

export type TurnBlock = Extract<Block, { kind: 'turn' }>

/** An open box with more steps than this is drawn as its header and its rows, so that one box
 * never mounts hundreds of rows at once. */
export const LARGE_RUN = 40
/** Steps of one run in one item once a run is split. */
export const CHUNK = 25

export type TranscriptItem =
  | { key: string; type: 'row'; ordinals: readonly number[]; row: Row }
  /** A whole turn box in one item. */
  | { key: string; type: 'turn'; ordinals: readonly number[]; block: TurnBlock }
  /** The header of a large open box; its rows follow as `turn-member` items. */
  | { key: string; type: 'turn-head'; ordinals: readonly number[]; block: TurnBlock }
  | {
      key: string
      type: 'turn-member'
      ordinals: readonly number[]
      block: TurnBlock
      row: Row
      /** The part of a tool run this item holds; the whole row when it was not split. */
      steps: readonly ToolStep[] | null
      /** Closes the frame: the last row, or the last part of the last run. */
      last: boolean
      /** Carries the run's Copy and Fork: the last part of the run. */
      closesRun: boolean
    }
  /** The reply tail, the live lists, the controls: anything that is not a durable block. */
  | { key: string; type: 'extra'; ordinals: readonly number[]; node: ReactNode }

const rowKey = (row: Row): string => (row.kind === 'entry' ? row.entry.id : row.key)

export const ordinalsOfRow = (row: Row): number[] =>
  row.kind === 'entry' ? [row.entry.ordinal]
    : row.kind === 'tools' ? row.steps.flatMap((step) => (step.ordinal === null ? [] : [step.ordinal]))
      : []

/** The steps of a box, to tell a large one. */
export const stepsOf = (block: TurnBlock): number => block.summary.tools

/** Every key whose choice a box keeps: its rows' keys, so a prepend that moves the first row keeps
 * the box as the reader left it. */
export const boxKeys = (block: TurnBlock): string[] => block.inside.map(rowKey)

/** The items of `blocks` in order, then `extras`. `lead` goes before them. `isOpen` says whether a
 * box is open: only an open large box becomes several items. */
export function transcriptItems(
  blocks: readonly Block[],
  extras: readonly TranscriptItem[],
  options: { isOpen?: (block: TurnBlock) => boolean; lead?: readonly TranscriptItem[] } = {},
): TranscriptItem[] {
  const items: TranscriptItem[] = [...(options.lead ?? [])]
  for (const block of blocks) {
    if (block.kind === 'row') {
      const { row } = block
      items.push({ key: `row:${rowKey(row)}`, type: 'row', ordinals: ordinalsOf(row), row })
      continue
    }
    const ordinals = block.ordinals
    if (stepsOf(block) <= LARGE_RUN || options.isOpen?.(block) !== true) {
      items.push({ key: block.key, type: 'turn', ordinals, block })
      continue
    }
    items.push({ key: block.key, type: 'turn-head', ordinals, block })
    block.inside.forEach((row, at) => {
      const lastRow = at === block.inside.length - 1
      const base = `${block.key}/${rowKey(row)}`
      if (row.kind === 'tools' && row.steps.length > CHUNK) {
        for (let from = 0; from < row.steps.length; from += CHUNK) {
          const steps = row.steps.slice(from, from + CHUNK)
          const closesRun = from + CHUNK >= row.steps.length
          items.push({
            key: `${base}#${from / CHUNK}`, type: 'turn-member', ordinals: ordinalsOfSteps(steps), block, row, steps,
            last: lastRow && closesRun, closesRun,
          })
        }
      } else {
        items.push({ key: base, type: 'turn-member', ordinals: ordinalsOf(row), block, row, steps: null, last: lastRow, closesRun: true })
      }
    })
  }
  return [...items, ...extras]
}

const ordinalsOf = ordinalsOfRow
const ordinalsOfSteps = (steps: readonly ToolStep[]): number[] =>
  steps.flatMap((step) => (step.ordinal === null ? [] : [step.ordinal]))

/** The index of the item to scroll to for `ordinal`: the narrowest one that covers it. */
export function itemCovering(items: readonly TranscriptItem[], ordinal: number): number {
  return items.findLastIndex((item) => item.ordinals.includes(ordinal))
}
