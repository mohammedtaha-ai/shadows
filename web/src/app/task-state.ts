// One job: where a task stands, told in one word, one icon and one tone wherever a page names it.

import {
  Check, Circle, CircleAlert, CircleCheck, CircleDashed, CircleDot, CircleQuestionMark, CircleStop, CircleX, Eye, GitCommitHorizontal,
  LoaderCircle, type LucideIcon, RotateCcw, UserRound,
} from 'lucide-react'
import type { AttemptState, Confirmation, StandsOver } from '@/api/runs'
import { partOf } from '@/api/task-label'
import type { TaskProgress } from '@/api/workflows'
import { useMessages } from '@/i18n'
import { taskStateMessages } from './task-state-messages'

export type TaskState =
  | 'not_started' | 'working' | 'waits_for_review' | 'check_failed' | 'failed' | 'stopped' | 'interrupted'
  | 'handed_back' | 'done' | 'done_unpassed'
  /** A divided task some of whose parts began, and none runs now. */
  | 'begun'
  /** Marked done with nothing behind the mark, or with checks of which only some proved anything. */
  | 'done_unproved' | 'done_partly'
  /** Its progress has no answer yet, or the read of it failed: neither says anything of the task. */
  | 'unread' | 'unreadable'

export interface TaskFacts {
  done: boolean
  /** The latest attempt's state; null when it never began. */
  attempt: AttemptState | null
  /** Shadows' own run of its checks, where the page has it. */
  checks?: Confirmation['state'] | null
  /** What a done mark was made over; null where the page has not read it. */
  standsOver?: StandsOver | null
  /** It is marked done and a check of it did not pass in the project's last recheck. */
  noLongerHolds?: boolean
  /** The Planner may add no more to it, so the person decides. */
  handedBack?: boolean
}

/** A done mark is somebody's word: only one that checks stand behind, its own or its parts', reads plainly
 * done. A mark older than the record of it is not known to stand over nothing, so it stays done. */
function doneState(over: StandsOver | null): TaskState {
  switch (over) {
    case 'not_passed': return 'done_unpassed'
    case 'partly_proved': return 'done_partly'
    case 'proved_nothing': case 'unchecked': case 'no_checks': case 'no_commit': return 'done_unproved'
    case 'passed': case 'parts': case 'unknown': case null: return 'done'
  }
}

/** A commit is work nobody judged yet: it is never told as a success. */
export function taskState({
  done, attempt, checks, standsOver = null, noLongerHolds = false, handedBack = false,
}: TaskFacts): TaskState {
  const unpassed = checks === 'not_passed'
  if (done) return unpassed || noLongerHolds ? 'done_unpassed' : doneState(standsOver)
  switch (attempt) {
    // A divided task runs no attempt of its own, yet its own checks can fail after its parts.
    case null: return unpassed ? 'check_failed' : 'not_started'
    case 'running': return 'working'
    case 'committed': return handedBack ? 'handed_back' : unpassed ? 'check_failed' : 'waits_for_review'
    default: return attempt
  }
}

/** Where a task stands by a plan's progress read, an unanswered or failed read included. A divided task runs no
 * attempt of its own, so its parts say whether it began. */
export function progressState(read: { data: readonly TaskProgress[] | undefined; error: unknown }, task: number): TaskState {
  if (read.data === undefined) return read.error == null ? 'unread' : 'unreadable'
  const row = read.data.find(entry => entry.task === task)
  if (row !== undefined && !row.done && row.state === null) {
    const parts = read.data.filter(entry => partOf(entry.task)?.task === task)
    if (parts.some(part => part.state === 'running')) return 'working'
    if (parts.some(part => part.done || part.state !== null)) return 'begun'
  }
  return row === undefined ? 'unreadable'
    : taskState({ done: row.done, attempt: row.state, standsOver: row.stands_over, noLongerHolds: row.no_longer_holds })
}

type Tone = 'quiet' | 'active' | 'attention' | 'bad' | 'good'

export interface Look { icon: LucideIcon; tone: Tone }

export const TASK_STATE_LOOK: Record<TaskState, Look> = {
  not_started: { icon: Circle, tone: 'quiet' },
  working: { icon: LoaderCircle, tone: 'active' },
  begun: { icon: CircleDot, tone: 'active' },
  waits_for_review: { icon: Eye, tone: 'attention' },
  check_failed: { icon: CircleAlert, tone: 'bad' },
  failed: { icon: CircleX, tone: 'bad' },
  stopped: { icon: CircleStop, tone: 'attention' },
  interrupted: { icon: RotateCcw, tone: 'attention' },
  handed_back: { icon: UserRound, tone: 'attention' },
  done: { icon: CircleCheck, tone: 'good' },
  done_unpassed: { icon: CircleAlert, tone: 'attention' },
  done_unproved: { icon: Check, tone: 'quiet' },
  done_partly: { icon: Check, tone: 'quiet' },
  unread: { icon: CircleDashed, tone: 'quiet' },
  unreadable: { icon: CircleQuestionMark, tone: 'attention' },
}

/** A tone's text colour, and the border and fill of a pill in it. The word always stands with it. */
export const TONE_CLASS: Record<Tone, { text: string; pill: string }> = {
  quiet: { text: 'text-muted-foreground', pill: 'border-border' },
  active: { text: 'text-accent-line', pill: 'border-accent-line/40 bg-accent-line/10' },
  attention: { text: 'text-warning', pill: 'border-warning/40 bg-warning/10' },
  bad: { text: 'text-destructive-foreground', pill: 'border-destructive/50 bg-destructive/10' },
  good: { text: 'text-success', pill: 'border-success/40 bg-success/10' },
}

/** The word for where a task stands, in the chosen language. */
export function useTaskStateWord(): (state: TaskState) => string {
  return useMessages(taskStateMessages)
}

/** One attempt in a task's history. Its commit is a fact of the attempt, whatever was judged after it, so it
 * keeps a word of its own; the rest is told as the task tells it. */
export const ATTEMPT_LOOK: Record<AttemptState, Look> = {
  running: TASK_STATE_LOOK.working,
  committed: { icon: GitCommitHorizontal, tone: 'quiet' },
  stopped: TASK_STATE_LOOK.stopped,
  interrupted: TASK_STATE_LOOK.interrupted,
  failed: TASK_STATE_LOOK.failed,
}

/** The word for how one attempt stands or ended. */
export function useAttemptWord(): (state: AttemptState) => string {
  const t = useMessages(taskStateMessages)
  return state => t(state === 'committed' ? 'attemptCommitted' : state === 'running' ? 'working' : state)
}
