// One job: the contract conflict an executor reported on one attempt, with Core's current stop and delivery facts.

import { useQuery } from '@tanstack/react-query'
import { attemptConflictQuery, type TaskConflict } from '@/api/runs'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { useAttemptWord } from '../task-state'
import { tasksMessages } from '../tasks-messages'

const DELIVERY: Record<TaskConflict['delivery'], 'conflictPending' | 'conflictDelivered' | 'conflictNoPlanner'> = {
  pending: 'conflictPending',
  delivered: 'conflictDelivered',
  no_planner: 'conflictNoPlanner',
}

/** The conflict of one attempt, or nothing when it reported none. */
export function ConflictPanel({ attemptId }: { attemptId: string }) {
  const t = useMessages(tasksMessages)
  const stateWord = useAttemptWord()
  const conflict = useQuery(attemptConflictQuery(attemptId))
  if (conflict.error !== null) return <ErrorLine error={conflict.error} />
  const c = conflict.data
  if (c == null) return null
  return (
    <section aria-label={t('conflictLabel')} className="mt-2 space-y-1 rounded border border-warning/40 p-2">
      <p className="font-semibold">{t('conflictLabel')}</p>
      <p><span className="font-semibold">{t('conflictExpected')}</span> <span dir="auto" className="whitespace-pre-wrap break-words">{c.expected}</span></p>
      <p><span className="font-semibold">{t('conflictObserved')}</span> <span dir="auto" className="whitespace-pre-wrap break-words">{c.observed}</span></p>
      <ul className="list-disc ps-5">
        {c.evidence.map((e, i) => (
          <li key={i}>
            <span dir="ltr" className="font-mono">{e.line === null ? e.path : `${e.path}:${e.line}`}</span>{' '}
            <span dir="auto" className="whitespace-pre-wrap break-words">{e.summary}</span>
          </li>
        ))}
      </ul>
      <p className="text-muted-foreground">
        {t('conflictSummary', {
          state: stateWord(c.attempt_state).toLowerCase(),scope: t(c.scope_held ? 'scopeHeld' : 'scopeReleased'), delivery: t(DELIVERY[c.delivery]),
        })}
      </p>
    </section>
  )
}
