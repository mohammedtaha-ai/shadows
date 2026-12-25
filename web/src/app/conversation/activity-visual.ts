// One job: which NYLRA state the open conversation is in, from the facts it already
// holds. Core's statuses are read as they come; nothing here decides a status.

import type { WaitingPermission } from '@/api/permissions'
import type { ThreadEntry } from '@/api/threads'
import type { ActivityState } from '../activity-mark'
import type { Turn } from './turn-state'

export interface ActivityFacts {
  /** The turn running now. */
  running: Turn | null
  /** The newest turn, running or not. */
  latest: Turn | null
  /** The stream is connected right now. */
  live: boolean
  /** The running turn's `turn-end` already arrived. */
  ended: boolean
  /** A permission request of the running turn is waiting for the person. */
  waiting: boolean
  /** A tool call of the running turn is pending or in progress. */
  busy: boolean
  /** The running turn's own reply is streaming text. */
  writing: boolean
  /** The running turn has not said anything yet. */
  thinking: boolean
}

/** What the hidden live region says when the state changes, once per change. */
export const ACTIVITY_TEXT: Record<ActivityState, string> = {
  thinking: 'Thinking',
  tool: 'Running a tool',
  writing: 'Writing the reply',
  waiting: 'Waiting for your approval',
  completed: 'Completed',
  error: 'Failed',
  idle: '',
}

export interface ActivityVisual {
  state: ActivityState
  /** The operation the state belongs to; a new one restarts the animation. */
  operationId: string | null
  /** The transcript shows the mark: while a turn works, and once for its ending. */
  showTail: boolean
  /** What the running turn asked the person to allow and still waits for, by title. */
  asked?: readonly string[]
}

/** The request a permission card stands for, when it is still waiting in this thread. */
export function matchingPermission(entry: ThreadEntry, waiting: readonly WaitingPermission[]): WaitingPermission | undefined {
  const requestId = typeof entry.card?.request_id === 'string' ? entry.card.request_id : null
  if (requestId === null) return undefined
  return waiting.find((value) => value.thread_id === entry.thread_id && value.request_id === requestId)
}

/** A live request belongs to the running turn unless its card names another one. */
export function asksForTurn(entry: ThreadEntry, running: Turn | null): boolean {
  return entry.kind === 'PermissionAsked' && running !== null
    && (entry.operation_id === null || entry.operation_id === running.id)
}

/** What the running turn asked for and no entry has settled yet, by title, in a thread nobody answers from here. */
export function askedIn(entries: readonly ThreadEntry[], running: Turn | null): readonly string[] {
  const settled = new Set(entries.flatMap(entry =>
    entry.kind === 'PermissionAnswered' || entry.kind === 'PermissionRefused' ? [entry.card?.request_id] : []))
  return entries.filter(entry => asksForTurn(entry, running) && !settled.has(entry.card?.request_id)).map(entry => entry.body)
}

export function activityOf(facts: ActivityFacts): ActivityState {
  const { running, latest } = facts
  if (running === null) {
    if (latest?.status === 'Completed') return 'completed'
    if (latest?.status === 'Failed') return 'error'
    return 'idle'
  }
  if (running.stopRequested || !facts.live || facts.ended) return 'idle'
  if (facts.waiting) return 'waiting'
  if (facts.busy) return 'tool'
  if (facts.writing) return 'writing'
  if (facts.thinking || running.status === 'Pending') return 'thinking'
  return 'idle'
}
