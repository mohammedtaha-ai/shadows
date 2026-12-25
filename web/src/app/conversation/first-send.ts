import type { PlanningThread } from '@/api/threads'
// Orchestrate the draft's first send.

import { useQueryClient } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { useEffect, useRef } from 'react'
import { type TurnSettings, changeModel, openSession } from '@/api/sessions'
import { createThread, startTurn, threadsQuery } from '@/api/threads'
import { type Attempt, attemptFor } from '@/api/command-id'
import { ApiError } from '@/api/error'
import { saveAnchorAnswer, setAnchor, type ThreadPlanningAnchor } from '@/api/planning-context'
import { agentThreadsQuery } from '@/api/aylul-profiles'
import {noteCompanionSend} from '@/desktop'
import { useMessages } from '@/i18n'
import { tabId } from '@/stream'
import { conversationMessages } from './conversation-messages'
import { anchorWriteKey, anchorWriteRefused, carrySend } from './carried-send'
import { uploadImages, type PendingImage } from './upload-images'
import { DRAFT_SESSION_MODEL } from './draft-session'
import { openWithFocus } from '../focus-return'
import { passTalk } from '@/app/voice'
import { draftSent, keepPictures, keepText, keptDraft, takeDraft } from './kept-drafts'
import { receiveTyped } from './unsent-message'

/** The API requires a title; the first message and harness supply its meaningful replacements. */
const DRAFT_TITLE = 'New conversation'

/** Send from a draft: create the thread, set its planning anchor when the draft
 * has one, open its session, start the turn with the chosen settings, then replace the draft's URL
 * with the thread's. A failed create stays in the draft for a retry with the
 * same command id; a turn that fails once the thread exists goes to the
 * thread with its text and error, so a retry never makes a second thread.
 * A failed anchor goes with them, so the thread's retry sets it before any turn.
 * A person who left the draft while it sent stays where they went: the
 * thread shows in the sidebar, and nothing pulls them back to it.
 * Words said aloud are a message of their own: the talk goes on at the thread's page, and what
 * stood typed goes with it unsent. */
export function useFirstSend(place: string, projectId: string, harness: string, planId?: string, profile?: string, anchor?: ThreadPlanningAnchor,
  role = 'planner', targets: PlanningThread['targets'] = []) {
  const t = useMessages(conversationMessages)
  const queryClient = useQueryClient()
  const navigate = useNavigate()
  const create = useRef<Attempt | null>(null)
  const shown = useRef(true)
  useEffect(() => {
    shown.current = true
    return () => {
      shown.current = false
    }
  }, [])

  return async (commandId: string, text: string, chosen: TurnSettings, images: PendingImage[], changed: () => void, spoken: boolean): Promise<string> => {
    const request = {
      title: DRAFT_TITLE, harness, ...(profile === undefined ? {} : { profile }),
      ...(role === 'planner' ? {} : {
        agent_role: role,
        targets: [...targets].sort((a, b) => a.screen.id.localeCompare(b.screen.id)),
      }),
    }
    // A reload, or another window, may have asked for this conversation already.
    const asked = create.current = attemptFor(create.current ?? keptDraft(place)?.create ?? null, request)
    /** The first turn as the composer fingerprints it, there and on the thread's page: the same text
     * and settings sent again, from either, replay its command. */
    const turn = (settings: TurnSettings) => ({
      text, settings, ...(images.length === 0 ? {} : { attachments: images.map(image => image.key) }),
      focus: null, ...(planId === undefined ? {} : { plan: planId }),
    })
    // From here the text is the send's: a revisit finds an empty draft, unless
    // no thread came of it. Spoken words never were the draft's: who said them keeps them.
    const putBack = spoken ? () => {} : takeDraft(place, { create: asked, pending: attemptFor(null, turn(chosen), () => commandId) })
    let thread: PlanningThread
    try {
      thread = await createThread(projectId, { ...request, command_id: asked.commandId })
      await noteCompanionSend(thread.id)
    } catch (error) {
      putBack(!shown.current)
      throw error
    }
    void queryClient.invalidateQueries({ queryKey: threadsQuery(projectId).queryKey })
    if (profile !== undefined) void queryClient.invalidateQueries({ queryKey: agentThreadsQuery(profile).queryKey })
    const open = async () => {
      if (!shown.current) return
      // The same words may stand there too, from a time they could not be sent.
      const typed = spoken ? (keptDraft(place)?.text ?? '').replace(text, '').trim() : ''
      if (typed !== '') {
        receiveTyped(thread.id, typed)
        keepText(place, '')
      }
      // A talk keeps the keyboard on its own controls.
      if (!spoken || !passTalk(thread.id)) openWithFocus(thread.id)
      await navigate({
        to: '/projects/$projectId/threads/$threadId',
        params: { projectId, threadId: thread.id },
        replace: true,
      })
    }

    let settings: TurnSettings | null = null
    let anchorAttempt: Attempt | null = null
    try {
      if (anchor !== undefined) {
        const attempt = anchorAttempt = attemptFor(null, { threadId: thread.id, anchor })
        // A person can open the newly listed thread while its draft write is in flight.
        const write = queryClient.getMutationCache().build(queryClient, {
          mutationKey: anchorWriteKey(thread.id),
          scope: { id: thread.id },
          mutationFn: () => setAnchor(thread.id, attempt.commandId, anchor),
        })
        const saved = await write.execute(undefined)
        anchorAttempt = null
        await saveAnchorAnswer(queryClient, thread.id, saved)
      }
      let choices = await openSession(thread.id)
      if (profile !== undefined && chosen.model !== choices.current.model) {
        choices = await changeModel(thread.id, chosen.model)
      }
      settings = profile !== undefined || chosen.model === DRAFT_SESSION_MODEL
        ? { mode: chosen.mode, model: choices.current.model, effort: choices.current.effort }
        : chosen
      if (images.length > 0 && !choices.capabilities.image) {
        throw new Error(choices.capabilities.image_reason ?? t('noImages'))
      }
      const attachments = await uploadImages(thread.id, images, changed)
      const operationId = await startTurn(thread.id, commandId, text, settings, {
        plan: planId ?? null,
        clientTab: tabId(),
        attachments,
      })
      if (spoken) keepPictures(place, 0)
      draftSent(place)
      void open()
      return operationId
    } catch (error) {
      carrySend(thread.id, {
        text,
        images,
        attempt: attemptFor(null, turn(settings ?? chosen), error instanceof ApiError && error.problem.kind === 'daemon' && error.problem.code === 'COMMAND_CONFLICT' ? undefined : () => commandId),
        error: error instanceof Error ? error : new Error(String(error)),
        planId,
        spoken,
        anchor: anchorAttempt !== null && anchor !== undefined
          ? { kind: 'set', anchor: { value: anchor, attempt: anchorAttempt, refused: anchorWriteRefused(error) } }
          : undefined,
      })
      draftSent(place)
      void open()
      throw error
    }
  }
}
