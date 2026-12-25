// One job: who marked a task done, over what, and whether that still holds.

import { Link } from '@tanstack/react-router'
import { CircleAlert } from 'lucide-react'
import type { DoneBy, StandsOver, TaskRun } from '@/api/runs'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { useMoment } from '../moment'
import { proofMessages } from '../proof-messages'

const BY = {
  person: 'byPerson', planner: 'byPlanner', external: 'byExternal', shadows: 'byShadows', carried: 'byCarried', unknown: 'byUnknown',
} as const satisfies Record<DoneBy, string>

const OVER = {
  passed: 'overPassed', partly_proved: 'overPartly', proved_nothing: 'overNothing', not_passed: 'overNotPassed',
  unchecked: 'overUnchecked', no_checks: 'overNoChecks', no_commit: 'overNoCommit', parts: 'overParts', unknown: 'overUnknown',
} as const satisfies Record<StandsOver, string>

export function DoneMark({ run, projectId, workflowId, busy, onKeep }: {
  run: TaskRun; projectId: string; workflowId: string; busy: boolean; onKeep: () => void
}) {
  const t = useMessages(proofMessages)
  const moment = useMoment()
  const { done_by: by, done_at: at, stands_over: over, no_longer_holds: broken } = run
  if (!run.done) return null
  return <>
    {by != null && <p data-done-mark className="mt-2 text-xs text-muted-foreground">
      {t(BY[by])}{at !== null && <>{' · '}<time dateTime={at}>{moment(at)}</time></>}{over != null && <>{' · '}{t(OVER[over])}</>}
    </p>}
    {broken && <section data-no-longer-holds className="mt-3 max-w-2xl space-y-1.5 rounded-xl border border-warning/40 bg-warning/10 px-4 py-3 text-xs">
      <p className="flex items-start gap-1.5 font-medium text-warning"><CircleAlert aria-hidden className="mt-px size-3.5 shrink-0" />{t('noLonger')}</p>
      <p className="text-muted-foreground">{t('noLongerMore')}</p>
      <div className="flex flex-wrap items-center gap-3">
        <Button size="sm" variant="outline" disabled={busy} onClick={onKeep}>{t('keepDone')}</Button>
        <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId }}
          className="rounded text-accent-line underline underline-offset-2 outline-none focus-visible:ring-2 focus-visible:ring-ring">{t('seeRecheck')}</Link>
      </div>
    </section>}
  </>
}
