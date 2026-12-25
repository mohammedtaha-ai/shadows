// One job: what a person can do with a work where it stands.

import type { Work, WorkState } from '@/api/works'
import { type Came, hasResult } from './verdict'

export type Action = 'doneFiles' | 'doneOnly' | 'accept' | 'sendBack' | 'takeOver' | 'reject' | 'undo' | 'remove'

/** Back to its agent: a conversation's own work is spoken of in that conversation. Its checks take a result in, or not,
 * before the person is asked again. */
const fits = (work: Work) => (action: Action) =>
  !(action === 'sendBack' && work.owner.kind === 'thread') && !(action === 'accept' && work.reason?.kind === 'checking')

/** What can lead somewhere from each state. Core still decides, and says why when it does not. */
const OFFERED: Record<WorkState, readonly Action[]> = {
  opening: [],
  open: ['takeOver', 'reject'],
  ready: ['accept', 'sendBack', 'takeOver', 'reject'],
  applying: [],
  applied: ['undo', 'remove'],
  undone: ['remove'],
  rejected: ['remove'],
  deleted: [],
}

export const isYours = (work: Work) => work.state === 'open' && work.taken_over_at !== null

/** Both versions wait in its files for somebody to choose. */
export const isUnsettled = (work: Work) => work.brought_in !== null && !work.brought_in.settled

/** A result nobody judged stands as open, and so does one whose task was marked done until Core has sent it on. */
export const offeredOf = (work: Work, came: Came, done: boolean): readonly Action[] => {
  // A done mark would send its agent's result on, not what the person makes of it.
  const offered: readonly Action[] = isYours(work) ? ['sendBack', 'reject']
    : work.state === 'deleted' && work.applied_commit !== null ? ['undo']
    // A state from a newer Core than this page offers nothing.
    : work.state !== 'open' ? OFFERED[work.state] ?? []
    // Buttons that change under the hand are worse than ones that come a moment later.
    : came === 'reading' ? []
    : !hasResult(came) ? isUnsettled(work) && came === 'stopped' ? ['sendBack', 'takeOver', 'reject'] : OFFERED.open
    : done ? OFFERED.ready : ['doneFiles', 'doneOnly', 'sendBack', 'takeOver', 'reject']
  return offered.filter(fits(work))
}
