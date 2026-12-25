// One job: drawing where a task stands, its icon always beside its word or named by it.

import { cn } from 'cn'
import type { AttemptState } from '@/api/runs'
import {
  ATTEMPT_LOOK, type Look, TASK_STATE_LOOK, TONE_CLASS, type TaskState, useAttemptWord, useTaskStateWord,
} from './task-state'

/** The icon of any state in its tone; its word stands beside it, or names it as `name`. */
export function LookIcon({ look: { icon: Icon, tone }, className, name }: { look: Look; className?: string; name?: string }) {
  return <Icon {...(name === undefined ? { 'aria-hidden': true } : { role: 'img', 'aria-label': name })}
    className={cn('size-3.5 shrink-0', TONE_CLASS[tone].text, tone === 'active' && 'motion-safe:animate-spin', className)} />
}

/** The icon alone, in its tone. Without `named` its word must stand beside it or in the name of what holds it. */
export function TaskStateIcon({ state, named = false, className }: { state: TaskState; named?: boolean; className?: string }) {
  const word = useTaskStateWord()
  return <LookIcon look={TASK_STATE_LOOK[state]} className={className} name={named ? word(state) : undefined} />
}

const PILL = 'rounded-full border px-2.5 py-0.5 font-medium'

/** The icon with its word; `pill` puts both in a bordered pill. */
export function TaskStateMark({ state, pill = false, className }: { state: TaskState; pill?: boolean; className?: string }) {
  const word = useTaskStateWord()
  const look = TASK_STATE_LOOK[state]
  const tone = TONE_CLASS[look.tone]
  return (
    <span data-task-state={state}
      className={cn('inline-flex items-center gap-1.5 text-xs', tone.text, pill && [PILL, tone.pill], className)}>
      <LookIcon look={look} />{word(state)}
    </span>
  )
}

/** One attempt of a task's history, in the same pill. */
export function AttemptMark({ state }: { state: AttemptState }) {
  const word = useAttemptWord()
  const look = ATTEMPT_LOOK[state]
  const tone = TONE_CLASS[look.tone]
  return <span className={cn('inline-flex items-center gap-1.5 text-xs', tone.text, PILL, tone.pill)}>
    <LookIcon look={look} />{word(state)}
  </span>
}
