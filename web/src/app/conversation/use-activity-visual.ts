// One job: the open conversation's NYLRA state, live inputs included, and how long its
// ending stays in the transcript.

import { useQuery } from '@tanstack/react-query'
import { useEffect, useMemo, useState } from 'react'
import { waitingPermissionsQuery } from '@/api/permissions'
import { durationMs } from '../activity-motion'
import { activityOf, asksForTurn, type ActivityVisual } from './activity-visual'
import { liveSteps } from './activity-rows'
import type { useConversation } from './use-conversation'

type Ending = { op: string; state: 'completed' | 'error' }
const NOTHING_ASKED: readonly string[] = []

export function useActivityVisual(threadId: string, c: ReturnType<typeof useConversation>): ActivityVisual {
  const { running, latest, stream, entries } = c
  const live = stream.connection === 'live'
  // The waiting list is Core's answer for every thread, so the state never depends on which
  // entries are loaded; the project's events keep it fresh.
  const permissions = useQuery(waitingPermissionsQuery)
  // A loaded card that names another turn does not make this one wait.
  const cards = useMemo(() => new Map((entries.data ?? []).flatMap(entry =>
    entry.kind === 'PermissionAsked' && typeof entry.card?.request_id === 'string' ? [[entry.card.request_id, entry] as const] : [])),
  [entries.data])
  const asked = useMemo(() => running === null || permissions.error !== null ? NOTHING_ASKED
    : (permissions.data ?? []).filter(request => request.thread_id === threadId
      && (cards.get(request.request_id) === undefined || asksForTurn(cards.get(request.request_id)!, running)))
      .map(request => request.title), [running, permissions.error, permissions.data, threadId, cards])
  const waiting = asked.length > 0
  const turnId = running?.id ?? null
  // A text delta changes neither the tools nor the entries, so it does not scan the history.
  const busy = useMemo(() => turnId !== null && liveSteps(Object.values(stream.tools), entries.data ?? [], turnId, false)
    .some((step) => step.status === 'pending' || step.status === 'in_progress'), [turnId, stream.tools, entries.data])
  const writing = running !== null && c.replyOperationId === running.id && c.reply?.live === true && c.reply.tail !== ''
  const state = activityOf({
    running, latest, live,
    ended: running !== null && stream.lastTurnEnd?.op === running.id,
    waiting, busy, writing, thinking: c.thinking,
  })

  // Only a turn seen running on a live, caught-up stream may be celebrated; a
  // conversation opened on a finished turn shows its result without motion. The
  // follow-ups are made during render, as the reply state's are.
  const [track, setTrack] = useState<{ thread: string; seen: string | null; ending: Ending | null }>({ thread: threadId, seen: null, ending: null })
  const runningId = running?.id ?? null
  const latestId = latest?.id ?? null
  if (track.thread !== threadId) {
    setTrack({ thread: threadId, seen: null, ending: null })
  } else if (runningId !== null && live && stream.caughtUp && track.seen !== runningId) {
    setTrack({ thread: threadId, seen: runningId, ending: null })
  } else if (runningId === null && track.seen !== null && track.seen === latestId && (latest?.status === 'Completed' || latest?.status === 'Failed')) {
    setTrack({ thread: threadId, seen: null, ending: { op: latestId, state: latest.status === 'Completed' ? 'completed' : 'error' } })
  } else if (!live && track.ending !== null) {
    setTrack({ ...track, ending: null })
  }
  const ending = track.ending
  useEffect(() => {
    if (ending === null) return
    const timer = setTimeout(() => setTrack((held) => (held.ending === ending ? { ...held, ending: null } : held)), durationMs(ending.state))
    return () => clearTimeout(timer)
  }, [ending])

  return {
    state,
    operationId: runningId ?? latestId,
    showTail: ending !== null || (running !== null && state !== 'idle'),
    asked: state === 'waiting' ? asked : NOTHING_ASKED,
  }
}
