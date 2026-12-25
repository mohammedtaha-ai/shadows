// One job: what an open conversation's message box holds unsent, until it is sent or cleared.
//
// Each conversation has its own, kept in this browser as a draft's words are (kept-words.ts). The box
// reads and writes it here rather than in the page's state, so a send that ends after the person left
// still takes its words away, or puts them back. A draft's box is its page's alone; kept-drafts.ts
// holds its words.

import { type SetStateAction, useCallback, useEffect, useState, useSyncExternalStore } from 'react'
import type { Attempt } from '@/api/command-id'
import type { CarriedSend } from './carried-send'
import { keepPictures, keepText, keptDraft, watchDraft } from './kept-drafts'
import { type KeptWords, joinWords, readWords, threadPlace, watchWords, writeWords } from '../kept-words'

export interface UnsentMessage {
  text: string
  /** The command of the box's own text since a send of it did not end well; the same text
   * sent again, also after leaving or a reload, is the same message. */
  pending: Attempt | null
  /** Spoken words that wait in the text, with the command each was sent by, if any. */
  readonly waiting: Map<string, Attempt | null>
  /** The plan a draft's first message was about, while that message is unsent. */
  planId: string | undefined
  /** The first message already put here; its page may offer it again. */
  carried: Attempt | null
  /** Pictures that stood with the words, here now or lost by leaving. */
  pictures: number
  /** Whether a reload would find the words. */
  kept: boolean
  /** The conversation it belongs to; none for a draft. */
  readonly threadId: string | null
}

const messages = new Map<string, UnsentMessage>()
const listeners = new Set<() => void>()

function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => { listeners.delete(listener) }
}

function save(message: UnsentMessage): void {
  const { threadId, text, pictures, pending, waiting, planId } = message
  if (threadId === null) return
  const written = writeWords(threadPlace(threadId), {
    text, pictures, pending, planId, waiting: [...waiting].filter(([words]) => text.includes(words)),
  })
  Object.assign(message, written)
}

function change(message: UnsentMessage, next: Partial<UnsentMessage>): void {
  Object.assign(message, next)
  save(message)
  listeners.forEach(listener => listener())
}

/** Nothing drawn depends on it, so nothing is told. With new words, keep the words first: this
 * writes the ones the message holds. */
export function keepAttempt(message: UnsentMessage, attempt: Attempt | null): void {
  if (message.pending === attempt) return
  message.pending = attempt
  save(message)
}

const empty = (threadId: string | null, words: KeptWords | null | undefined): UnsentMessage => ({
  text: words?.text ?? '', pending: words?.pending ?? null, waiting: new Map(words?.waiting), planId: words?.planId,
  carried: null, pictures: words?.pictures ?? 0, kept: true, threadId,
})

/** Another window changed the words. Words that are only here are never replaced. */
function hear(message: UnsentMessage, words: KeptWords | null): void {
  const text = words?.text ?? ''
  Object.assign(message, {
    text: message.kept ? text : joinWords(text, message.text),
    pending: words?.pending ?? null, planId: words?.planId, pictures: words?.pictures ?? 0,
  })
  message.waiting.clear()
  for (const [said, attempt] of words?.waiting ?? []) message.waiting.set(said, attempt)
  listeners.forEach(listener => listener())
}

function messageOf(threadId: string): UnsentMessage {
  const known = messages.get(threadId)
  if (known !== undefined) return known
  const message = empty(threadId, readWords(threadPlace(threadId)))
  messages.set(threadId, message)
  watchWords(threadPlace(threadId),words => hear(message, words))
  return message
}

/** Puts a draft's first message that failed once its conversation existed in that conversation's
 * box, once. A draft keeps its words at its own place. */
export function receiveFirst(threadId: string, first: CarriedSend): void {
  const message = messageOf(threadId)
  if (message.carried === first.attempt) return
  Object.assign(message, {
    text: [first.text, message.text].filter(Boolean).join('\n\n'),
    pending: first.attempt, planId: first.planId, carried: first.attempt, pictures: first.images?.length ?? 0,
  })
  // Said again, they are the same message, and leave the box once it went.
  if (first.spoken) message.waiting.set(first.text, first.attempt)
  save(message)
}

/** Puts what stood typed in a draft in the box of the conversation that words said aloud there made. */
export function receiveTyped(threadId: string, text: string): void {
  const message = messageOf(threadId)
  change(message, { text: [message.text, text].filter(Boolean).join('\n\n') })
}

/** The conversation's message as it was left, or the draft's. */
function open(threadId: string | null, place: string | null, first: CarriedSend | null): UnsentMessage {
  if (threadId === null) return empty(null, place === null ? null : keptDraft(place))
  if (first !== null) receiveFirst(threadId, first)
  return messageOf(threadId)
}

export function useUnsentMessage(threadId: string | null, place: string | null, first: CarriedSend | null) {
  const [message] = useState(() => open(threadId, place, first))
  const text = useSyncExternalStore(subscribe, () => message.text)
  const planId = useSyncExternalStore(subscribe, () => message.planId)
  const kept = useSyncExternalStore(subscribe, () => message.kept)
  const setText = useCallback((next: SetStateAction<string>) => {
    change(message, { text: typeof next === 'function' ? next(message.text) : next })
  }, [message])
  const clearPlan = useCallback(() => change(message, { planId: undefined }), [message])
  useEffect(() => {
    if (place === null) return
    const written = keepText(place, text)
    if (written !== null) change(message, written)
  }, [message, place, text])
  useEffect(() => place === null ? undefined : watchDraft(place, words => hear(message, words)), [message, place])
  /** Says how many pictures stand with the words now. */
  const setPictures = useCallback((pictures: number) => {
    if (place !== null) keepPictures(place, pictures)
    else if (message.pictures !== pictures) change(message, { pictures })
  }, [message, place])
  return { message, text, setText, planId, clearPlan, setPictures, kept }
}
