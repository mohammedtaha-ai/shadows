import { taskLabel } from '@/api/task-label'
import { useQuery } from '@tanstack/react-query'
import { type AttemptChecks, attemptChecksQuery } from '@/api/runs'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useMessages } from '@/i18n'
import { CheckRow } from '../check-row'
import { ErrorLine } from '../error-line'
import { tasksMessages } from '../tasks-messages'

type T = ReturnType<typeof useMessages<keyof typeof tasksMessages.en>>

/** The executor's report and Shadows' confirmation stay separate, as Core records them. */
export function ChecksPanel({ attemptId, projectId }: { attemptId: string; projectId: string }) {
  const t = useMessages(tasksMessages)
  const query = useQuery(attemptChecksQuery(attemptId, projectId))
  const result = query.data
  return <section aria-label={t('checksHeading')} className="space-y-2 border-t border-border pt-3">
    <h3 className="text-sm font-semibold">{t('checksHeading')}</h3>
    {result === undefined ? query.error === null && <SkeletonContent label={t('checksLoading')} layout="detail" /> : <>
      <p role="status" className="text-xs text-muted-foreground">{confirmationLabel(result, t)}</p>
      {result.checks.length > 0 && <ul className="space-y-2">{result.checks.map((check) => (
        <CheckRow key={`${check.for_task}:${check.id}`} check={check} showHeadRange={result.confirmation.head === null} />
      ))}</ul>}
    </>}
    {query.error !== null && <ErrorLine error={query.error} />}
  </section>
}

function confirmationLabel({ confirmation: { state, head, waiting_for: wait }, checks }: AttemptChecks, t: T): string {
  const at = head === null ? '' : t('confAt', { sha: head.slice(0, 7) })
  switch (state) {
    case 'none': return t('confNone')
    case 'running': return t('confRunning')
    case 'passed': {
      // Core lets a contract check that could not run stand among the passed ones, though it judged nothing.
      const notRun = checks.filter(check => check.outcome === 'not_run').length
      if (notRun === 0) return `${t('confPassed')}${at}`
      const passed = checks.filter(check => check.outcome === 'passed').length
      return passed === 0 ? t('confNothingRan') : `${t('confNotAllRan', { passed, notRun })}${at}`
    }
    case 'not_passed': return `${t('confNotPassed')}${at}`
    case 'waiting':
      if (wait?.kind === 'recheck') return t('confWaitRecheck')
      if (wait?.task == null) return t('confWaitQuiet')
      return t('confWaitTask', { task: taskLabel(wait.task), kind: wait.kind })
  }
}
