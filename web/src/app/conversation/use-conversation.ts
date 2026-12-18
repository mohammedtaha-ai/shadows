// One job: binding one open conversation to the daemon — its stream, its
// entries, its turns — as the state its screen draws.

import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useEffect, useMemo, useReducer, useState } from 'react'
import { headReadGeneration, operationsQuery } from '@/api/threads'
import { replaceChoices, replaceCommands } from '@/api/sessions'
import { invalidateQueue } from '@/api/threads'
import type { Limits, PlanShowFrame, UsageFrame } from '@/stream'
import { tabId } from '@/stream'
import { useThreadStream } from '@/stream'
import { initialReply, replyReducer, shownReply } from './reply'
import { initialTurnState, latestTurn, runningTurn, turnReducer } from './turn-state'
import { type ContextFigures, latestContext } from './usage'
import { useCommands } from './use-commands'
import { useEntryHistory } from './use-entry-history'

const QUEUE_EVENTS = new Set(['MessageQueued', 'QueuedMessageRemoved', 'QueuedMessageSent', 'QueuedMessageFailed'])

/** Mount once per thread (key the caller by thread id): the reducers here
 * hold that one thread's turns and reply.
 *
 * The stream also keeps this thread's plans current, for its cards and side
 * panel through the stream owner. `onShowHere` hears a plan the Planner showed
 * for this tab: a live `plan-show` naming this tab's id, never a
 * replayed card and never another tab's. */
export function useConversation(threadId: string, onShowHere?: (show: PlanShowFrame) => void, projectId?: string) {
  const [turns, dispatchTurn] = useReducer(turnReducer, initialTurnState)
  const [reply, dispatchReply] = useReducer(replyReducer, initialReply)
  // The latest the harness reported live; a report that left a figure out
  // keeps the one before it.
  const [reported, dispatchUsage] = useReducer(
    (held: Reported, u: UsageFrame): Reported => ({
      context:
        u.contextUsed !== null || u.contextWindow !== null
          ? { contextUsed: u.contextUsed, contextWindow: u.contextWindow }
          : held.context,
      limits: u.limits ?? held.limits,
    }),
    { context: null, limits: null },
  )

  const queryClient = useQueryClient()
  const stream = useThreadStream(
    threadId,
    (event, live, current) => {
      dispatchTurn({ type: 'event', event, now: Date.now() })
      if (live && QUEUE_EVENTS.has(event.kind)) invalidateQueue(queryClient, threadId)
      if (live && event.kind === 'ThreadEntryAppended') {
        const ordinal = agentOrdinal(event.payload)
        if (ordinal !== null) {
          dispatchReply({
            type: 'agent-entry',
            ordinal,
            message: (event.payload as { kind?: unknown }).kind === 'AgentMessage',
            streaming: current.streaming,
          })
        }
      }
    },
    (notice) => {
      if (notice.type === 'options') replaceChoices(queryClient, threadId, notice.choices)
      if (notice.type === 'commands') replaceCommands(queryClient, threadId, notice.commands)
      if (notice.type === 'usage') dispatchUsage(notice.usage)
      if (
        notice.type === 'plan-show' &&
        notice.show.threadId === threadId &&
        notice.show.targetTab === tabId()
      ) {
        onShowHere?.(notice.show)
      }
    },
    projectId,
  )

  const live = stream.connection === 'live'
  useEffect(() => {
    if (live) invalidateQueue(queryClient, threadId)
  }, [live, queryClient, threadId])

  const commands = useCommands(threadId)
  const entries = useEntryHistory(threadId)
  const operations = useQuery(operationsQuery(threadId))
  useEffect(() => {
    if (operations.data !== undefined) {
      dispatchTurn({ type: 'snapshot', operations: operations.data, now: Date.now() })
    }
  }, [operations.data])

  const running = runningTurn(turns)
  const runningText = running === null ? undefined : stream.streaming[running.id]
  // Follow streamed text during render: an effect would add a nested update
  // for every delta and can exceed React's update depth on a long reply.
  const streamed = { op: running?.id ?? null, text: runningText }
  const [applied, setApplied] = useState<typeof streamed>({ op: null, text: undefined })
  if (applied.op !== streamed.op || applied.text !== streamed.text) {
    setApplied(streamed)
    dispatchReply({ type: 'stream', ...streamed })
  }

  const replyTurn = turns.find((turn) => turn.id === reply.op)
  // The head read that was newest when the turn was learned to have ended. A read begun
  // before then may miss the turn's last entries, so only a later one lets the reply go.
  // Taken during render, as the reply state's follow-ups are.
  const [ended, setEnded] = useState<{ op: string; generation: number } | null>(null)
  if (replyTurn?.endedAt != null && ended?.op !== replyTurn.id) {
    setEnded({ op: replyTurn.id, generation: headReadGeneration(queryClient, threadId) })
  }
  const ordinals = useMemo(() => new Set(entries.data?.map((entry) => entry.ordinal)), [entries.data])
  const shown = shownReply(reply, {
    ordinals,
    completedGeneration: entries.completedReadGeneration,
    endedGeneration: ended?.op === reply.op ? ended.generation : null,
  })

  return {
    stream,
    entries,
    running,
    latest: latestTurn(turns),
    reply: shown,
    /** The turn the shown reply belongs to; only the running turn's counts as writing. */
    replyOperationId: reply.op,
    // Between its turn-end and its durable ending a turn still runs, but has
    // finished talking.
    thinking: running !== null && shown === null && stream.lastTurnEnd?.op !== running.id,
    label: running === null ? undefined : stream.labels[running.id],
    // Whether a turn is running is known: the snapshot answered or the
    // replay ended. Until then Send could start a second turn beside one.
    known: operations.isSuccess || stream.caughtUp,
    started: (id: string) => dispatchTurn({ type: 'started', id }),
    /** Each turn as the operations route last answered it, newest first. */
    operations: operations.data,
    operationRead: operations,
    /** Context as last reported: live, else as the newest turn ended with it. */
    context: reported.context ?? latestContext(operations.data ?? []),
    /** Account limits reported live on this conversation's stream, if any. */
    limits: reported.limits,
    commands,
  }
}

interface Reported {
  context: ContextFigures | null
  limits: Limits | null
}

/** Every kind the turn's agent writes cuts the reply there, so streamed text is
 * not displayed twice and each call sits where it ran. */
const AGENT_KINDS: ReadonlySet<unknown> = new Set(['AgentMessage', 'ToolCall', 'Subagent'])

/** The ordinal of an announced entry the turn's agent wrote, else `null`. The
 * payload of `ThreadEntryAppended` is `{ordinal, kind}`. */
export function agentOrdinal(payload: unknown): number | null {
  if (typeof payload !== 'object' || payload === null) return null
  const { ordinal, kind } = payload as { ordinal?: unknown; kind?: unknown }
  return AGENT_KINDS.has(kind) && typeof ordinal === 'number' ? ordinal : null
}
