// One job: drawing where a work stands, its icon always beside its word.

import { cn } from 'cn'
import type { Work } from '@/api/works'
import { TONE_CLASS } from '../task-state'
import { LookIcon } from '../task-state-mark'
import { standingOf, useWorkStandingWord, WORK_LOOK } from './work-state'

export function WorkStateMark({ work, finished = false }: {
  work: Pick<Work, 'state' | 'reason' | 'applied_commit' | 'accepted_over' | 'taken_over_at'>
  /** Its agent committed a result that nobody has judged. */
  finished?: boolean
}) {
  const word = useWorkStandingWord()
  const standing = standingOf(work, finished)
  const look = WORK_LOOK[standing]
  const tone = TONE_CLASS[look.tone]
  return (
    <span data-work-state={standing} className={cn('inline-flex shrink-0 items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-xs font-medium', tone.text, tone.pill)}>
      <LookIcon look={look} />{word(standing)}
    </span>
  )
}
