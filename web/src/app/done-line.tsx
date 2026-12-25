// One job: who marked a task done, when, and what its checks had said by then.

import type { TaskRun } from '@/api/runs'
import { useMessages } from '@/i18n'
import { useMoment } from './moment'
import { proofMessages } from './proof-messages'

const BY = {
  person: 'byPerson', planner: 'byPlanner', external: 'byExternal', shadows: 'byShadows', carried: 'byCarried', unknown: 'byUnknown',
} as const

const OVER = {
  passed: 'overPassed', partly_proved: 'overPartly', proved_nothing: 'overNothing', not_passed: 'overNotPassed',
  unchecked: 'overUnchecked', no_checks: 'overNoChecks', no_commit: 'overNoCommit', parts: 'overParts', unknown: 'overUnknown',
} as const

/** Typed here until the generated document names both; an older Core sends neither. */
type Mark = Pick<TaskRun, 'done' | 'done_at'> & { done_by?: keyof typeof BY | null; stands_over?: keyof typeof OVER | null }

export function DoneLine({ run, brief = false, className }: {
  run: TaskRun
  /** Where the checks themselves are shown: that they passed is not said twice. */
  brief?: boolean
  className?: string
}) {
  const t = useMessages(proofMessages)
  const moment = useMoment()
  const { done, done_at: at, done_by: by, stands_over: over }: Mark = run
  if (!done || by == null) return null
  const said = over == null || (brief && over === 'passed') ? null : OVER[over] ?? 'overUnknown'
  return (
    <span data-done-mark className={className}>
      {t(BY[by] ?? 'byUnknown')}{at !== null && <>{' · '}<time dateTime={at}>{moment(at)}</time></>}{said !== null && <>{' · '}{t(said)}</>}
    </span>
  )
}
