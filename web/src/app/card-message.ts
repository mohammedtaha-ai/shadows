// One job: what a person writes on a card of a conversation, sent to it as their next message.

import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useCallback, useEffect, useRef, useState } from 'react'
import { attemptFor } from '@/api/command-id'
import { ApiError } from '@/api/error'
import { sessionQuery } from '@/api/sessions'
import { invalidateEntries, invalidateOperations, invalidateQueue, invalidateThreadLists, queueMessage } from '@/api/threads'
import { tabId } from '@/stream'
import { cardPlace, type KeptWords, readWords, watchWords, writeWords } from './kept-words'

const NONE: KeptWords = { text: '' }

export interface CardMessage {
  /** What stands in the card's field, also after the page was left or loaded again. */
  readonly text: string
  readonly setText: (text: string) => void
  /** Whether a reload would find it. */
  readonly kept: boolean
  /** Sends `message`, which carries the words: a turn when nothing runs in the conversation, else a
   * message that waits its turn. Answers whether Core has it; only then do the words go. */
  readonly send: (message: string) => Promise<boolean>
  readonly sending: boolean
  readonly error: Error | null
}

/** `about` names the card in its conversation; without a conversation nothing is kept or sent. */
export function useCardMessage(threadId: string | null, about: string): CardMessage {
  const client = useQueryClient()
  const place = threadId === null ? null : cardPlace(threadId, about)
  const [words, setWords] = useState<KeptWords>(() => (place === null ? null : readWords(place)) ?? NONE)
  const [kept, setKept] = useState(true)
  const latest = useRef(words)
  const hold = useCallback((next: KeptWords) => {
    latest.current = next
    setWords(next)
  }, [])
  const write = useCallback((next: KeptWords) => {
    if (place === null) return
    const written = writeWords(place, next)
    hold({ ...next, text: written.text })
    setKept(written.kept)
  }, [place, hold])
  // Another window on the same card wrote, or sent.
  useEffect(() => place === null ? undefined : watchWords(place, heard => hold(heard ?? NONE)), [place, hold])

  const { mutateAsync, isPending, error } = useMutation({
    networkMode: 'always',
    mutationFn: async ({ threadId, message }: { threadId: string; message: string }) => {
      const { current: settings } = await client.fetchQuery(sessionQuery(threadId))
      // The same words sent again after an answer was lost are the same message.
      const attempt = attemptFor(latest.current.pending ?? null, { message, settings })
      write({ ...latest.current, pending: attempt })
      return queueMessage(threadId, attempt.commandId, message, settings, { clientTab: tabId() })
    },
    onSuccess: () => write(NONE),
    onError: error => {
      if (error instanceof ApiError && error.problem.kind === 'daemon' && error.problem.code === 'COMMAND_CONFLICT') {
        write({ ...latest.current, pending: null })
      }
    },
    onSettled: (_answer, _error, { threadId }) => {
      invalidateEntries(client, threadId)
      invalidateOperations(client, threadId)
      invalidateQueue(client, threadId)
      invalidateThreadLists(client)
    },
  })
  return {
    text: words.text,
    setText: useCallback(text => write({ ...latest.current, text }), [write]),
    kept,
    send: useCallback(message => threadId === null ? Promise.resolve(false)
      : mutateAsync({ threadId, message }).then(() => true, () => false), [threadId, mutateAsync]),
    sending: isPending,
    error,
  }
}
