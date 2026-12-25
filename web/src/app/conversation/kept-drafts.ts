// One job: what a person wrote in a draft they left, until they come back to it.
//
// Each draft has its own place — its project or agent, with the plan, anchor or screens it is about —
// and only that place gets it back, also after a reload (kept-words.ts says why it is on disk). A send
// takes the text away as it starts, so what was sent never returns; a send that made no thread puts it
// back. A reload that cuts a send finds the text too, with the send's commands: nobody knows then
// whether it arrived, and sent again it is the same message.

import { useSyncExternalStore } from 'react'
import type { Attempt } from '@/api/command-id'
import { type DraftChoices, type KeptWords, type Written, draftPlace, readWords, watchWords, writeWords } from '../kept-words'

const drafts = new Map<string, KeptWords>()
/** How often a failed send came back to a place its draft had left. */
const returns = new Map<string, number>()
const listeners = new Set<() => void>()
/** The first message a page put at a place, by the place. */
const offered = new Map<string, string>()
/** What the open page of a place does when another window changes the draft. */
const pages = new Map<string, Set<(words: KeptWords | null) => void>>()

const holds = (kept: KeptWords | undefined) => kept !== undefined && (kept.text !== '' || (kept.pictures ?? 0) > 0)

/** The place's record as this window has it, read from the browser once. */
function at(place: string): KeptWords | undefined {
  if (!drafts.has(place)) {
    drafts.set(place, readWords(draftPlace(place)) ?? { text: '' })
    watchWords(draftPlace(place),words => {
      drafts.set(place, words ?? { ...drafts.get(place), text: '', pictures: 0 })
      pages.get(place)?.forEach(page => page(words))
    })
  }
  return drafts.get(place)
}

function save(place: string, words: KeptWords): Written {
  const written = writeWords(draftPlace(place), words)
  drafts.set(place, { ...words, text: written.text })
  return written
}

/** The draft left at `place`, when it holds anything. */
export function keptDraft(place: string): KeptWords | undefined {
  const kept = at(place)
  return holds(kept) ? kept : undefined
}

/** Answers what now stands there, or `null` when that is what stood. */
export function keepText(place: string, text: string): Written | null {
  const before = at(place)
  if (before?.text === text) return null
  // Changed words are another message. The conversation a lost answer may have made is still theirs,
  // until they are cleared.
  return save(place, { ...before, text, pending: undefined, create: text === '' ? undefined : before?.create })
}

/** Puts a first message for the Planner in the empty box of a project's new conversation, open or not.
 * It is not sent. Answers whether it stands there: the person's own words stay, also those on their way. */
export function offerDraft(projectId: string, text: string): boolean {
  // The place draft.tsx gives a conversation about its project alone.
  const place = JSON.stringify({ projectId })
  const before = at(place)
  const untouched = before?.text === offered.get(place) && !before?.pictures
  if (!untouched && (holds(before) || holds(readWords(draftPlace(place)) ?? undefined))) return false
  const choices = before?.choices && { ...before.choices, role: 'planner', targets: undefined }
  const words = { text, choices }
  offered.set(place, text)
  save(place, words)
  pages.get(place)?.forEach(page => page(words))
  return true
}

/** Puts words said aloud, which no conversation took, after what stands at `place`, whose page is gone. */
export function leaveWords(place: string, words: string): void {
  const text = at(place)?.text ?? ''
  if (!text.includes(words)) keepText(place, text.trim() === '' ? words : `${text.trimEnd()} ${words}`)
}

/** How many pictures stand with the words: they are not kept, so a reload has only their number. */
export function keepPictures(place: string, pictures: number): void {
  const before = at(place)
  if ((before?.pictures ?? 0) !== pictures) save(place, { ...before, text: before?.text ?? '', pictures })
}

export function keepChoices(place: string, choices: DraftChoices): void {
  const next = { ...at(place), text: at(place)?.text ?? '', choices }
  drafts.set(place, next)
  if (holds(next)) save(place, next)
}

/** Readdresses the open draft, as when its plan is taken off it. Text already
 * waiting at `to` is kept above it; the answer then is false, and the page must
 * read the draft again. */
export function moveDraft(from: string, to: string): boolean {
  const moving = at(from)
  const waiting = keptDraft(to)?.text
  save(from, { text: '' })
  save(to, { ...moving, text: [waiting, moving?.text].filter(Boolean).join('\n\n') })
  return waiting === undefined
}

/** Takes the draft at `place` for a send made by `commands`. Call the answer when the send made no
 * thread; `left` when the page it came from is gone. */
export function takeDraft(place: string, commands: { create: Attempt; pending: Attempt } | null = null): (left: boolean) => void {
  const taken = keptDraft(place)
  if (taken !== undefined) {
    save(place, { ...taken, ...commands })
    // The browser holds it until `draftSent`, for a reload; this window no longer shows it.
    drafts.set(place, { choices: taken.choices, text: '' })
  }
  return (left) => {
    // Newer words at the same place win over the ones that failed to leave.
    if (taken === undefined || keptDraft(place) !== undefined) return
    save(place, { ...taken, ...commands })
    if (!left) return
    returns.set(place, (returns.get(place) ?? 0) + 1)
    listeners.forEach((listener) => listener())
  }
}

/** The words taken from `place` are a conversation's now. Newer ones written there stay. */
export function draftSent(place: string): void {
  const kept = at(place)
  if (!holds(kept)) save(place, { text: '', choices: kept?.choices })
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

/** Tells the open page of `place` what another window made of its draft. */
export function watchDraft(place: string, page: (words: KeptWords | null) => void): () => void {
  const open = pages.get(place) ?? new Set()
  pages.set(place, open.add(page))
  return () => { open.delete(page) }
}
