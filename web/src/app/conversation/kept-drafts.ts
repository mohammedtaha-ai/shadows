// One job: what a person wrote in a draft they left, until they come back to it.
//
// Held in this tab's memory and nowhere else: an unsent message may name things
// the person would not write to disk. Each draft has its own place — its project
// or agent, with the plan, anchor or screens it is about — and only that place
// gets it back. A send takes the text away as it starts, so what was sent never
// returns; a send that made no thread puts it back.

import { useSyncExternalStore } from 'react'
import type { ScreenScope } from '@/api/design-targets'

/** Whom the text is for, so it comes back addressed as it was. */
export interface DraftChoices {
  readonly harness: string
  readonly role: string
  /** Undefined while the draft follows the screens its link names. */
  readonly targets: ScreenScope[] | undefined
}

interface Kept {
  text: string
  choices?: DraftChoices
}

const drafts = new Map<string, Kept>()
/** How often a failed send came back to a place its draft had left. */
const returns = new Map<string, number>()
const listeners = new Set<() => void>()

/** The draft left at `place`, when it holds text. */
export function keptDraft(place: string): Readonly<Kept> | undefined {
  const kept = drafts.get(place)
  return kept === undefined || kept.text === '' ? undefined : kept
}

export function keepText(place: string, text: string): void {
  drafts.set(place, { ...drafts.get(place), text })
}

export function keepChoices(place: string, choices: DraftChoices): void {
  drafts.set(place, { text: '', ...drafts.get(place), choices })
}

/** Readdresses the open draft, as when its plan is taken off it. Text already
 * waiting at `to` is kept above it; the answer then is false, and the page must
 * read the draft again. */
export function moveDraft(from: string, to: string): boolean {
  const moving = drafts.get(from)
  drafts.delete(from)
  const waiting = keptDraft(to)?.text
  const text = [waiting, moving?.text].filter(Boolean).join('\n\n')
  drafts.set(to, { ...moving, text })
  return waiting === undefined
}

/** Takes the draft at `place` for a send. Call the answer when the send made no
 * thread; `left` when the page it came from is gone. */
export function takeDraft(place: string): (left: boolean) => void {
  const taken = drafts.get(place)
  if (taken !== undefined) drafts.set(place, { ...taken, text: '' })
  return (left) => {
    // Newer words at the same place win over the ones that failed to leave.
    if (taken === undefined || keptDraft(place) !== undefined) return
    drafts.set(place, taken)
    if (!left) return
    returns.set(place, (returns.get(place) ?? 0) + 1)
    listeners.forEach((listener) => listener())
  }
}

function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => { listeners.delete(listener) }
}

/** Changes when a failed send puts its text back at a draft the person has
 * since reopened. Key the draft's page by it. */
export function useReturnedDrafts(place: string): number {
  return useSyncExternalStore(subscribe, () => returns.get(place) ?? 0)
}
