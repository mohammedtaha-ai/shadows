// One job: what an open conversation's message box holds unsent, until it is sent or cleared.
//
// Held in this tab's memory and nowhere else, as a draft's words are (kept-drafts.ts), and each
// conversation has its own. The box reads and writes it here rather than in the page's state, so
// a send that ends after the person left still takes its words away, or puts them back.

import { type SetStateAction, useCallback, useState, useSyncExternalStore } from 'react'
import type { Attempt } from '@/api/command-id'
import type { CarriedSend } from './carried-send'
import { keptDraft } from './kept-drafts'

export interface UnsentMessage {
  text: string
  /** The command of the box's own text since a send of it did not end well; the same text
   * sent again, also after leaving, is the same message. */
  pending: Attempt | null
  /** Spoken words that wait in the text, with the command each was sent by, if any. */
  readonly waiting: Map<string, Attempt | null>
  /** The plan a draft's first message was about, while that message is unsent. */
  planId: string | undefined
  /** The first message already put here; its page may offer it again. */
  carried: Attempt | null
}

const messages = new Map<string, UnsentMessage>()
const listeners = new Set<() => void>()

function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => { listeners.delete(listener) }
}

function change(message: UnsentMessage, next: Partial<UnsentMessage>): void {
  Object.assign(message, next)
  listeners.forEach(listener => listener())
}

/** Nothing drawn depends on it, so nothing is told. */
export function keepAttempt(message: UnsentMessage, attempt: Attempt | null): void {
  message.pending = attempt
}

const empty = (text = ''): UnsentMessage => ({ text, pending: null, waiting: new Map(), planId: undefined, carried: null })

/** The conversation's message as it was left, with a draft's first message that failed once
 * the conversation existed. A draft keeps its words at its own place. */
function open(threadId: string | null, place: string | null, first: CarriedSend | null): UnsentMessage {
  if (threadId === null) return empty(place === null ? '' : keptDraft(place)?.text)
  const message = messages.get(threadId) ?? empty()
  messages.set(threadId, message)
  if (first !== null && message.carried !== first.attempt) {
    Object.assign(message, {
      text: [first.text, message.text].filter(Boolean).join('\n\n'),
      pending: first.attempt, planId: first.planId, carried: first.attempt,
    })
  }
  return message
}

export function useUnsentMessage(threadId: string | null, place: string | null, first: CarriedSend | null) {
  const [message] = useState(() => open(threadId, place, first))
  const text = useSyncExternalStore(subscribe, () => message.text)
  const planId = useSyncExternalStore(subscribe, () => message.planId)
  const setText = useCallback((next: SetStateAction<string>) => {
    change(message, { text: typeof next === 'function' ? next(message.text) : next })
  }, [message])
  const clearPlan = useCallback(() => change(message, { planId: undefined }), [message])
  return { message, text, setText, planId, clearPlan }
}
