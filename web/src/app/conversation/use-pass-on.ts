// One job: sending the words of an AYLUL agent's reply to a Planner, as the person left them.

import { useMutation, useQueryClient } from '@tanstack/react-query'
import { createContext, useRef, useState } from 'react'
import { type Attempt, attemptFor } from '@/api/command-id'
import { ApiError } from '@/api/error'
import { sessionQuery } from '@/api/sessions'
import {
  createThread, invalidateEntries, invalidateOperations, invalidateQueue, invalidateThreadLists, queueMessage, type ThreadEntry,
} from '@/api/threads'
import { tabId } from '@/stream'
import { cardPlace, readWords, writeWords } from '../kept-words'

/** The agent whose words may be passed on from here; null where there is none, or it may read no project. */
export const PassingAgent = createContext<string | null>(null)

export type Destination =
  | { kind: 'existing'; projectId: string; threadId: string }
  | { kind: 'new'; projectId: string; harness: string }

/** The API requires a title; the first message replaces it. */
const NEW_TITLE = 'New conversation'

/** The words stay in this browser until they are sent, so a form left half way is found again. */
export function usePassOn(reply: ThreadEntry) {
  const client = useQueryClient()
  const place = cardPlace(reply.thread_id, `pass-on:${reply.id}`)
  const [found] = useState(() => readWords(place))
  const [words, setWords] = useState(found?.text ?? reply.body)
  const [kept, setKept] = useState(true)
  const sent = useRef<Attempt | null>(found?.pending ?? null)
  const made = useRef<Attempt | null>(found?.create ?? null)
  const keep = (text: string) => setKept(writeWords(place, { text, pending: sent.current, create: made.current }).kept)

  const { mutate, isPending, error, data } = useMutation({
    networkMode: 'always',
    mutationFn: async ({ to, text }: { to: Destination; text: string }) => {
      let threadId = to.kind === 'existing' ? to.threadId : ''
      if (to.kind === 'new') {
        // Pressed again after a failure, it is the same conversation and not a second one.
        made.current = attemptFor(made.current, { project: to.projectId, harness: to.harness, reply: reply.id })
        keep(text)
        threadId = (await createThread(to.projectId, {
          command_id: made.current.commandId, title: NEW_TITLE, harness: to.harness,
        })).id
      }
      const { current: settings } = await client.fetchQuery(sessionQuery(threadId))
      sent.current = attemptFor(sent.current, { threadId, text, settings })
      keep(text)
      const queued = await queueMessage(threadId, sent.current.commandId, text, settings,
        { clientTab: tabId(), passedFrom: reply.id })
      return { projectId: to.projectId, threadId, queued }
    },
    onSuccess: ({ threadId }) => {
      sent.current = null
      made.current = null
      writeWords(place, { text: '' })
      invalidateEntries(client, threadId)
      invalidateOperations(client, threadId)
      invalidateQueue(client, threadId)
    },
    onError: failure => {
      if (failure instanceof ApiError && failure.problem.kind === 'daemon' && failure.problem.code === 'COMMAND_CONFLICT') sent.current = null
    },
    // A conversation may have been made although the words did not follow.
    onSettled: () => { invalidateThreadLists(client) },
  })
  return {
    words,
    /** Whether a reload would find the words. */
    kept,
    write: (text: string) => { setWords(text); keep(text) },
    send: (to: Destination) => { if (!isPending) mutate({ to, text: words.trim() }) },
    sending: isPending,
    error,
    /** Where the words went, once Core has them. */
    arrived: data,
  }
}
