// One job: the words of a tool group's summary and of each step's line.

import type { CallKind } from '@/api/threads'
import type { ToolStep } from './activity-rows'
import { activityMessages } from './activity-messages'
import { inEnglish, type Say } from './say'
import { toolText } from './tool-text'

type Key = keyof (typeof activityMessages)['en']
type Kind = CallKind | 'other'

/** Counted by distinct targets rather than calls. */
const BY_TARGET: Readonly<Record<Kind, boolean>> = {
  read: true, edit: true, delete: true, move: true,
  search: false, execute: false, fetch: false, think: false, switch_mode: false, other: false,
}

const VERBS: Readonly<Record<Kind, Key | null>> = {
  read: 'verbRead',
  edit: 'verbEdit',
  delete: 'verbDelete',
  move: 'verbMove',
  search: 'verbSearch',
  execute: 'verbExecute',
  fetch: 'verbFetch',
  think: 'verbThink',
  switch_mode: 'verbSwitch_mode',
  other: null,
}

const wordsOf = (kind: CallKind | null): Kind =>
  kind !== null && kind in BY_TARGET ? kind : 'other'

const english = inEnglish(activityMessages)

/** ` +A −R`, each part only when it is above zero. */
function counts(added: number | null, removed: number | null): string | null {
  const parts = [
    added !== null && added > 0 ? `+${added}` : null,
    removed !== null && removed > 0 ? `−${removed}` : null,
  ].filter((part) => part !== null)
  return parts.length === 0 ? null : parts.join(' ')
}

/** "Read 3 files, ran 2 commands, edited a file +36", kinds in the order they first appear. */
export function groupSummary(steps: readonly ToolStep[], say: Say<Key> = english): string {
  const order: Kind[] = []
  for (const step of steps) {
    const key = wordsOf(step.kind)
    if (!order.includes(key)) order.push(key)
  }
  const phrases = order.map((key) => {
    const own = steps.filter((step) => wordsOf(step.kind) === key)
    const targets = new Set(own.flatMap((step) => (step.target === null ? [] : [step.target])))
    const n = BY_TARGET[key] && targets.size > 0 ? targets.size : own.length
    const phrase = say(`${key}${n === 1 ? 'One' : n === 2 ? 'Two' : 'Many'}` as Key, { n })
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
  const text = phrases.join(say('listJoin'))
  return text.charAt(0).toUpperCase() + text.slice(1)
}

/** One step's line: what it did, and for an edit its counts apart. */
/** `isolate` keeps the target and its lines left-to-right inside right-to-left words. */
export function stepLine(step: ToolStep, say: Say<Key> = english, isolate = false): { text: string; counts: string | null } {
  const own = step.kind === 'edit' ? counts(step.added, step.removed) : null
  if (step.sentence !== null) {
    // The step keeps the English sentence; a Shadows tool is worded again from its title.
    const again = /^mcp__shadows__/.test(step.title) ? toolText(step.title, say) : null
    return { text: again ?? step.sentence, counts: own }
  }
  const verbKey = VERBS[wordsOf(step.kind)]
  if (verbKey === null || step.target === null) return { text: step.title, counts: own }
  const lines =
    step.lines !== null && step.lines.length === 2 ? ` (${step.lines[0]}–${step.lines[1]})` : ''
  const where = isolate ? `\u2066${step.target}${lines}\u2069` : `${step.target}${lines}`
  return { text: `${say(verbKey)} ${where}`, counts: own }
}
