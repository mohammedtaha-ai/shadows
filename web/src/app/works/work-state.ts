// One job: where a work stands, in one word, one icon and one tone wherever a page names it.

import { CircleAlert, CircleCheck, CircleHelp, CircleX, Eye, Hand, LoaderCircle, PencilLine, Trash2, Undo2 } from 'lucide-react'
import type { Work, WorkState } from '@/api/works'
import { useMessages } from '@/i18n'
import type { Look } from '../task-state'
import { stateMessages } from './state-messages'

/** `yours` is one the person took over, `held` a ready result that something keeps out, `checking` one whose checks run now, `applied_over` one the
 * person let in over its checks. `unknown` is from a newer Core than this page. */
export type WorkStanding = WorkState | 'yours' | 'held' | 'checking' | 'applied_over' | 'unknown'

/** A result that came in stays in when the work's own copy is deleted. */
export function standingOf({ state, reason, applied_commit, accepted_over, taken_over_at }: Pick<Work, 'state' | 'reason' | 'applied_commit' | 'accepted_over' | 'taken_over_at'>, finished = false): WorkStanding {
  if (state === 'open' && taken_over_at !== null) return 'yours'
  // Core sends a result on once its task is marked done, and that too waits for the person.
  if (state === 'open' && finished) return 'ready'
  if (state === 'applied' || (state === 'deleted' && applied_commit !== null)) return accepted_over == null ? 'applied' : 'applied_over'
  if (state === 'ready' && reason !== null) return reason.kind === 'checking' ? 'checking' : 'held'
  return state in WORK_LOOK ? state : 'unknown'
}

export const WORK_LOOK: Record<WorkStanding, Look> = {
  opening: { icon: LoaderCircle, tone: 'active' },
  // Its agent may have stopped, so nothing turns.
  open: { icon: PencilLine, tone: 'quiet' },
  yours: { icon: Hand, tone: 'attention' },
  ready: { icon: Eye, tone: 'attention' },
  held: { icon: CircleAlert, tone: 'attention' },
  checking: { icon: LoaderCircle, tone: 'active' },
  applying: { icon: LoaderCircle, tone: 'active' },
  applied: { icon: CircleCheck, tone: 'good' },
  applied_over: { icon: CircleAlert, tone: 'attention' },
  undone: { icon: Undo2, tone: 'quiet' },
  rejected: { icon: CircleX, tone: 'quiet' },
  deleted: { icon: Trash2, tone: 'quiet' },
  unknown: { icon: CircleHelp, tone: 'quiet' },
}

export function useWorkStandingWord(): (standing: WorkStanding) => string {
  return useMessages(stateMessages)
}
