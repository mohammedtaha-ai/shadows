// Own delivery attempts so retries keep the command for the same message.

import { useIsMutating, useMutation, useQueryClient } from '@tanstack/react-query'
import { useCallback, useRef } from 'react'
import type { TurnSettings } from '@/api/sessions'
import { type Focus, queueMessage, startTurn, queuedQuery } from '@/api/threads'
import { type Attempt, attemptFor } from '@/api/command-id'
import { ApiError } from '@/api/error'
import { saveAnchorAnswer, setAnchor } from '@/api/planning-context'
import { noteCompanionSend } from '@/desktop'
import { tabId } from '@/stream'
import { type AnchorRecovery, anchorWriteKey, anchorWriteRefused, readAnchorRecovery, saveAnchorRecovery, useAnchorRecovery, wasCarried } from './carried-send'
import { uploadImages, type PendingImage } from './upload-images'
import type { SendTo } from './composer'
import type { SentMessage } from './composer-inbox'
import type { PointedTask } from './focus-chip'
import type { Turn } from './turn-state'
import { keepAttempt, type UnsentMessage } from './unsent-message'

interface Message {
  images: PendingImage[]
  text: string
  settings: TurnSettings
  pointed: PointedTask | null
  planId: string | undefined
  /** The person's words as typed, or said when `spoken`; `text` may add to them. */
  words: string
  spoken: boolean
  /** A message of an earlier turn, sent again as it went. It is not the box's: nothing of the box
   * goes with it, and nothing of it comes to the box. */
  again?: SentMessage
}

interface Send extends Message {
  commandId: string
}

const queueWriteKey = (threadId: string | null) => ['thread-queue-write', threadId] as const

const isConflict = (error: unknown) =>
  error instanceof ApiError && error.problem.kind === 'daemon' && error.problem.code === 'COMMAND_CONFLICT'

export function useSend({
  to, threadId, running, unsent, keep, imagesChanged, dropImages,
  clearPrompt, clearContinuedPlan, onStarted,
}: {
  to: SendTo
  threadId: string | null
  running: Turn | null
  /** What the box holds unsent, and the commands of the sends that failed. */
  unsent: UnsentMessage
  /** Puts spoken words that were not delivered in the box, with their command. */
  keep: (words: string, attempt: Attempt | null) => void
  imagesChanged: () => void
  dropImages: (sent: PendingImage[]) => void
  clearPrompt: (sent: { words: string; spoken: boolean }) => void
  clearContinuedPlan: () => void
  onStarted: (operationId: string) => void
}) {
  // The command id belongs to a pending send: made when Send is
  // pressed with no pending send, reused by a retry of that same send, and
  // dropped when it succeeds or when the prompt or a setting changes, so a
  // changed request is a new command rather than a COMMAND_CONFLICT.
  // Words said aloud are a message of their own beside the box's: each keeps its
  // command only while the same words wait in the box to be sent again.
  const { waiting } = unsent
  // By the turn whose message goes again: its own command until Core has it.
  const repeats = useRef(new Map<string, Attempt>())
  const anchorRecovery = useAnchorRecovery(threadId)
  const anchorMutations = useIsMutating({ mutationKey: anchorWriteKey(threadId), exact: true })
  const queueMutations = useIsMutating({ mutationKey: queueWriteKey(threadId), exact: true })
  const queryClient = useQueryClient()

  const clearAttempt = useCallback(() => keepAttempt(unsent, null), [unsent])

  function settled(commandId: string) {
    if (unsent.pending?.commandId === commandId) keepAttempt(unsent, null)
    for (const [words, attempt] of waiting) if (attempt?.commandId === commandId) waiting.set(words, null)
    for (const [turn, attempt] of repeats.current) if (attempt.commandId === commandId) repeats.current.delete(turn)
  }

  const conflicted = (error: Error, { commandId }: Send) => {
    if (isConflict(error)) settled(commandId)
  }

  async function finishAnchor(threadId: string, recovery: AnchorRecovery, withoutAnchor: boolean) {
    if (recovery.kind === 'set' && !withoutAnchor) {
      const { anchor } = recovery
      const answer = await setAnchor(threadId, anchor.attempt.commandId, anchor.value).catch(error => {
        saveAnchorRecovery(threadId, { kind: 'set', anchor: { ...anchor, refused: anchorWriteRefused(error) } })
        throw error
      })
      await saveAnchorAnswer(queryClient, threadId, answer)
    } else {
      const clear = recovery.kind === 'clear' ? recovery : {
        kind: 'clear' as const,
        attempt: attemptFor(null, { threadId, anchor: null }),
        unsettled: recovery.anchor.refused ? undefined : recovery.anchor,
      }
      // Once clear is chosen, even a lost clear answer must retry that same command.
      saveAnchorRecovery(threadId, clear)
      if (clear.unsettled !== undefined) {
        try {
          await setAnchor(threadId, clear.unsettled.attempt.commandId, clear.unsettled.value)
        } catch (error) {
          if (!anchorWriteRefused(error)) throw error
        }
        saveAnchorRecovery(threadId, { ...clear, unsettled: undefined })
      }
      await saveAnchorAnswer(queryClient, threadId, await setAnchor(threadId, clear.attempt.commandId, null))
    }
    saveAnchorRecovery(threadId, null)
  }

  const send = useMutation({
    mutationKey: anchorWriteKey(threadId),
    // The daemon is on this machine: a lost network must not hold a message back unsaid.
    networkMode: 'always',
    scope: threadId === null ? undefined : { id: threadId },
    mutationFn: async ({ commandId, text, settings, pointed, planId, images, again, spoken, withoutAnchor }: Send & { withoutAnchor: boolean }) =>{
      if('draft' in to)return to.draft(commandId,text,settings,images,imagesChanged,spoken)
      const recovery = readAnchorRecovery(to.threadId)
      if (recovery !== null) await finishAnchor(to.threadId, recovery, withoutAnchor)
      const attachments = again === undefined ? await uploadImages(to.threadId, images, imagesChanged) : [...again.attachments]
      await noteCompanionSend(to.threadId)
      return startTurn(to.threadId,commandId,text,settings,{
        focus:focusOf(pointed),plan:planId??null,clientTab:tabId(),attachments,
      })
    },
    onError: conflicted,
    onSuccess: (operationId, message) => {
      settled(message.commandId)
      if (message.again === undefined) {
        dropImages(message.images)
        clearContinuedPlan()
        clearPrompt(message)
      }
      onStarted(operationId)
    },
  })

  // While a turn runs Enter queues the message with the settings the menus
  // hold; it is sent when the turn ends or by Send now.
  const queue = useMutation({
    mutationKey: queueWriteKey(threadId),
    networkMode: 'always',
    mutationFn: async ({commandId,text,settings,pointed,planId,images}:Send)=>{
      const attachments = await uploadImages(threadId as string, images, imagesChanged)
      await noteCompanionSend(threadId as string)
      return queueMessage(threadId as string,commandId,text,settings,{
        focus:focusOf(pointed),plan:planId??null,clientTab:tabId(),attachments,
      })
    },
    // Keep the complete message until Core accepts it, so a refusal cannot
    // lose its text while the images remain selected.
    onSuccess: (_answer, message) => {
      dropImages(message.images)
      clearPrompt(message)
      settled(message.commandId)
      void queryClient.invalidateQueries({ queryKey: queuedQuery(threadId as string).queryKey })
    },
    onError: conflicted,
  })

  function attempt(message: Message): Attempt {
    const { text, settings, pointed, planId, images, words, spoken, again } = message
    if (again !== undefined) {
      const next = attemptFor(repeats.current.get(again.operationId) ?? null, { text, settings, attachments: again.attachments })
      repeats.current.set(again.operationId, next)
      return next
    }
    // The focus is part of the command: pointing elsewhere is a new one.
    const request = { text, settings, ...(images.length === 0 ? {} : { attachments: images.map(image => image.key) }), focus: focusOf(pointed), ...(planId === undefined ? {} : { plan: planId }) }
    if (spoken) return attemptFor(waiting.get(words) ?? null, request)
    let next = attemptFor(unsent.pending, request)
    // Sent from the box unchanged, spoken words are still the command that may have arrived.
    for (const attempt of waiting.values()) if (attempt?.fingerprint === next.fingerprint) next = attempt
    keepAttempt(unsent, next)
    return next
  }

  /** Settles once Core has the message or it is known not to; never rejects. */
  const deliver = (message: Message, withoutAnchor = false): Promise<'delivered' | 'failed'> => {
    const failed = (attempt: Attempt | null) => {
      if (message.spoken) keep(message.words, attempt)
      return 'failed' as const
    }
    if (anchorRecovery !== null && running !== null) return Promise.resolve(failed(null))
    const next = attempt(message)
    const args = { ...message, commandId: next.commandId, images: [...message.images] }
    const answer = running !== null && threadId !== null
      ? queue.mutateAsync(args) : send.mutateAsync({ ...args, withoutAnchor })
    return answer.then(() => 'delivered', error => wasCarried(error) ? 'failed' : failed(isConflict(error) ? null : next))
  }

  const sendingTyped = send.isPending && !send.variables.spoken && send.variables.again === undefined
  const queueingTyped = queue.isPending && !queue.variables.spoken
  // This page's own send counts among the writes; any other is the anchor's, or was started
  // here before the person left and came back.
  const othersBusy = anchorMutations > (send.isPending ? 1 : 0) || queueMutations > (queue.isPending ? 1 : 0)
  return {
    deliver,
    clearAttempt,
    sending: send.isPending,
    inFlight: send.isPending || queue.isPending || anchorMutations > 0 || queueMutations > 0,
    /** The box's own text is on its way; a spoken message leaves the box to the person. */
    boxInFlight: sendingTyped || queueingTyped || othersBusy,
    error: send.error ?? queue.error,
    anchorRecovery: anchorRecovery?.kind ?? null,
  }
}

/** What the turn sends: the task's id, never its number. */
function focusOf(pointed: PointedTask | null): Focus | null {
  if (pointed === null) return null
  return { workflow_id: pointed.workflowId, task_id: pointed.task.id, revision: pointed.revision }
}
