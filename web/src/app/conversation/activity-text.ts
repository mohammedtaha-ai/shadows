// One job: the words of a tool group's summary and of each step's line.

import { type TextKey, tr } from '@/i18n'
import type { CallKind } from '@/api/threads'
import type { ToolStep } from './activity-rows'

interface Words {
  /** Written per number of calls, or of distinct targets where `byTarget`. */
  text: TextKey
  byTarget: boolean
}

const WORDS: Readonly<Record<CallKind | 'other', Words>> = {
  read: { text: 'conversation.readFiles', byTarget: true },
  edit: { text: 'conversation.editedFiles', byTarget: true },
  delete: { text: 'conversation.deletedFiles', byTarget: true },
  move: { text: 'conversation.movedFiles', byTarget: true },
  search: { text: 'conversation.searchedTimes', byTarget: false },
  execute: { text: 'conversation.ranCommands', byTarget: false },
  fetch: { text: 'conversation.fetchedPages', byTarget: false },
  think: { text: 'conversation.thought', byTarget: false },
  switch_mode: { text: 'conversation.switchedMode', byTarget: false },
  other: { text: 'conversation.usedTools', byTarget: false },
}

const VERBS: Readonly<Record<CallKind | 'other', string | null>> = {
  read: tr('conversation.verbRead'),
  edit: tr('conversation.verbEdit'),
  delete: tr('conversation.verbDelete'),
  move: tr('conversation.verbMove'),
  search: tr('conversation.verbSearch'),
  execute: tr('conversation.verbRun'),
  fetch: tr('conversation.verbFetch'),
  think: tr('conversation.verbThink'),
  switch_mode: tr('conversation.switchMode'),
  other: null,
}

const wordsOf = (kind: CallKind | null): CallKind | 'other' =>
  kind !== null && kind in WORDS ? kind : 'other'

/** ` +A −R`, each part only when it is above zero. */
function counts(added: number | null, removed: number | null): string | null {
  const parts = [
    added !== null && added > 0 ? `+${added}` : null,
    removed !== null && removed > 0 ? `−${removed}` : null,
  ].filter((part) => part !== null)
  return parts.length === 0 ? null : parts.join(' ')
}

/** "Read 3 files, ran 2 commands, edited a file +36", kinds in the order they first appear. */
export function groupSummary(steps: readonly ToolStep[]): string {
  const order: (CallKind | 'other')[] = []
  for (const step of steps) {
    const key = wordsOf(step.kind)
    if (!order.includes(key)) order.push(key)
  }
  const phrases = order.map((key) => {
    const own = steps.filter((step) => wordsOf(step.kind) === key)
    const words = WORDS[key]
    const targets = new Set(own.flatMap((step) => (step.target === null ? [] : [step.target])))
    const n = words.byTarget && targets.size > 0 ? targets.size : own.length
    const phrase = tr(words.text, { count: n })
    if (key !== 'edit') return phrase
    const sum = (pick: (step: ToolStep) => number | null) =>
      own.some((step) => pick(step) !== null)
        ? own.reduce((total, step) => total + (pick(step) ?? 0), 0)
        : null
    const edited = counts(
      sum((step) => step.added),
      sum((step) => step.removed),
    )
    return edited === null ? phrase : `${phrase} ${edited}`
  })
  const text = phrases.join(tr('common.listSeparator'))
  return text.charAt(0).toUpperCase() + text.slice(1)
}

/** One step's line: what it did, and for an edit its counts apart. */
export function stepLine(step: ToolStep): { text: string; counts: string | null } {
  const own = step.kind === 'edit' ? counts(step.added, step.removed) : null
  if (step.sentence !== null) return { text: step.sentence, counts: own }
  const verb = VERBS[wordsOf(step.kind)]
  if (verb === null || step.target === null) return { text: step.title, counts: own }
  const lines =
    step.lines !== null && step.lines.length === 2 ? ` (${step.lines[0]}–${step.lines[1]})` : ''
  return { text: `${verb} ${step.target}${lines}`, counts: own }
}
