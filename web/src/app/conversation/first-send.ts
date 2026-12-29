import { tr } from '@/i18n'
import type { PlanningThread } from '@/api/threads'
// Orchestrate the draft's first send.

import { useQueryClient } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { useEffect, useRef } from 'react'
import { plainModel } from '@/api/model-groups'
import { type TurnSettings, changeEffort, changeMode, changeModel, openSession } from '@/api/sessions'
import { createThread, startTurn, threadsQuery } from '@/api/threads'
import { type Attempt, attemptFor } from '@/api/command-id'
import { ApiError } from '@/api/error'
import { saveAnchorAnswer, setAnchor, type ThreadPlanningAnchor } from '@/api/planning-context'
import { agentThreadsQuery } from '@/api/aylul-profiles'
import {noteCompanionSend} from '@/desktop'
import { tabId } from '@/stream'
import { anchorWriteKey, anchorWriteRefused, carrySend } from './carried-send'
import { startCall } from '@/app/live'
import { uploadImages, type PendingImage } from './upload-images'
import { DRAFT_SESSION_MODEL } from './draft-session'

/** The API requires a title; the first message and harness supply its meaningful replacements. */
const DRAFT_TITLE = 'New conversation'

function newThread(harness: string, profile: string | undefined, role: string, targets: PlanningThread['targets']) {
  return {
    title: DRAFT_TITLE, harness, ...(profile === undefined ? {} : { profile }),
    ...(role === 'planner' ? {} : {
      agent_role: role,
      targets: [...targets].sort((a, b) => a.screen.id.localeCompare(b.screen.id)),
    }),
  }
}

/** Call from a draft: a conversation of its own with the chosen settings, opened with the call on. */
export function useFirstCall(projectId: string, harness: string, profile?: string, role = 'planner', targets: PlanningThread['targets'] = []) {
  const queryClient = useQueryClient()
  const navigate = useNavigate()
  const create = useRef<Attempt | null>(null)
  return async (chosen: TurnSettings) => {
    const request = newThread(harness, profile, role, targets)
    create.current = attemptFor(create.current, request)
    const thread = await createThread(projectId, { ...request, command_id: create.current.commandId })
    void queryClient.invalidateQueries({ queryKey: threadsQuery(projectId).queryKey })
    if (profile !== undefined) void queryClient.invalidateQueries({ queryKey: agentThreadsQuery(profile).queryKey })
    // The call asks the agent with whatever its session holds.
    let { current } = chosen.model === DRAFT_SESSION_MODEL || plainModel(chosen.model) === chosen.model
      ? await openSession(thread.id) : await changeModel(thread.id, chosen.model)
    if (chosen.model !== DRAFT_SESSION_MODEL) {
      if (chosen.model !== current.model) current = (await changeModel(thread.id, chosen.model)).current
      if (chosen.effort !== null && chosen.effort !== current.effort) current = (await changeEffort(thread.id, chosen.effort)).current
    }
    if (chosen.mode !== current.mode) await changeMode(thread.id, crypto.randomUUID(), chosen.mode)
    void startCall(thread.id)
    await navigate({ to: '/projects/$projectId/threads/$threadId', params: { projectId, threadId: thread.id }, replace: true })
  }
}

/** Send from a draft: create the thread, set its planning anchor when the draft
 * has one, open its session, start the turn with the chosen settings, then replace the draft's URL
 * with the thread's. A failed create stays in the draft for a retry with the
 * same command id; a turn that fails once the thread exists goes to the
 * thread with its text and error, so a retry never makes a second thread.
 * A failed anchor goes with them, so the thread's retry sets it before any turn.
 * A person who left the draft while it sent stays where they went: the
 * thread shows in the sidebar, and nothing pulls them back to it. */
export function useFirstSend(projectId: string, harness: string, planId?: string, profile?: string, anchor?: ThreadPlanningAnchor,
  role = 'planner', targets: PlanningThread['targets'] = [],
  /** The message went to the new thread with its error; the draft no longer holds it. */
  moved: () => void = () => {}) {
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

  return async (commandId: string, text: string, chosen: TurnSettings, images: PendingImage[], changed: () => void): Promise<string> => {
    const request = newThread(harness, profile, role, targets)
    create.current = attemptFor(create.current, request)
    const thread = await createThread(projectId, { ...request, command_id: create.current.commandId })
    await noteCompanionSend(thread.id)
    void queryClient.invalidateQueries({ queryKey: threadsQuery(projectId).queryKey })
    if (profile !== undefined) void queryClient.invalidateQueries({ queryKey: agentThreadsQuery(profile).queryKey })
    const open = async () => {
      if (!shown.current) return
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
      // A saved provider's model opens its session there at once, never the account's first.
      let choices = plainModel(chosen.model) === chosen.model
        ? await openSession(thread.id)
        : await changeModel(thread.id, chosen.model)
      if (profile !== undefined && chosen.model !== choices.current.model) {
        choices = await changeModel(thread.id, chosen.model)
      }
      settings = profile !== undefined || chosen.model === DRAFT_SESSION_MODEL
        ? { mode: chosen.mode, model: choices.current.model, effort: choices.current.effort }
        : chosen
      if (images.length > 0 && !choices.capabilities.image) {
        throw new Error(choices.capabilities.image_reason ?? tr('conversation.noImages'))
      }
      const attachments = await uploadImages(thread.id, images, changed)
      const operationId = await startTurn(thread.id, commandId, text, settings, {
        plan: planId ?? null,
        clientTab: tabId(),
        attachments,
      })
      void open()
      return operationId
    } catch (error) {
      // The thread page's composer fingerprints what it sends the same way,
      // so sending the same text and settings there replays this command.
      const request = { text, settings: settings ?? chosen, ...(images.length === 0 ? {} : { attachments: images.map(image => image.key) }), focus: null, ...(planId === undefined ? {} : { plan: planId }) }
      carrySend(thread.id, {
        text,
        images,
        attempt: attemptFor(null, request, error instanceof ApiError && error.problem.kind === 'daemon' && error.problem.code === 'COMMAND_CONFLICT' ? undefined : () => commandId),
        error: error instanceof Error ? error : new Error(String(error)),
        planId,
        anchor: anchorAttempt !== null && anchor !== undefined
          ? { kind: 'set', anchor: { value: anchor, attempt: anchorAttempt, refused: anchorWriteRefused(error) } }
          : undefined,
      })
      moved()
      void open()
      throw error
    }
  }
}
