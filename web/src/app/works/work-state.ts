// One job: where a work stands, in one word, one icon and one tone wherever a page names it.

import { CircleAlert, CircleCheck, CircleX, Eye, LoaderCircle, PencilLine, Trash2, Undo2 } from 'lucide-react'
import type { Work, WorkState } from '@/api/works'
import { useMessages } from '@/i18n'
import type { Look } from '../task-state'
import { stateMessages } from './state-messages'

/** `held` is a ready result that something keeps out. */
export type WorkStanding = WorkState | 'held'

/** A result that came in stays in when the work's own copy is deleted. */
export function standingOf(work: Pick<Work, 'state' | 'reason' | 'applied_commit'>): WorkStanding {
  if (work.state === 'deleted' && work.applied_commit !== null) return 'applied'
  return work.state === 'ready' && work.reason !== null ? 'held' : work.state
}

export const WORK_LOOK: Record<WorkStanding, Look> = {
  opening: { icon: LoaderCircle, tone: 'active' },
  // Its agent may have stopped, so nothing turns.
  open: { icon: PencilLine, tone: 'quiet' },
  ready: { icon: Eye, tone: 'attention' },
  held: { icon: CircleAlert, tone: 'attention' },
  applying: { icon: LoaderCircle, tone: 'active' },
  applied: { icon: CircleCheck, tone: 'good' },
  undone: { icon: Undo2, tone: 'quiet' },
  rejected: { icon: CircleX, tone: 'quiet' },
  deleted: { icon: Trash2, tone: 'quiet' },
}

export function useWorkStandingWord(): (standing: WorkStanding) => string {
  return useMessages(stateMessages)
}
