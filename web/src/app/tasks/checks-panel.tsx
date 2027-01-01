import { formatList, tr } from '@/i18n'
import { taskLabel } from '@/api/task-label'
import { useQuery } from '@tanstack/react-query'
import { type Confirmation, attemptChecksQuery } from '@/api/runs'
import { SkeletonContent } from '@/components/ui/skeleton'
import { CheckRow } from '../check-row'
import { ErrorLine } from '../error-line'

/** The executor's report and Shadows' confirmation stay separate, as Core records them. */
export function ChecksPanel({ attemptId, projectId }: { attemptId: string; projectId: string }) {
  const query = useQuery(attemptChecksQuery(attemptId, projectId))
  const result = query.data
  return <section aria-label={tr('tasks.checks')} className="space-y-2 border-t border-border pt-3">
    <h3 className="text-sm font-semibold">{tr('tasks.checks')}</h3>
    {result === undefined ? query.error === null && <SkeletonContent label={tr('tasks.readingTheChecks')} layout="detail" /> : <>
      <p role="status" className="text-xs text-muted-foreground">{confirmationLabel(result.confirmation)}</p>
      {result.checks.length > 0 && <ul className="space-y-2">{result.checks.map((check) => (
        <CheckRow key={`${check.for_task}:${check.id}`} check={check} showHeadRange={result.confirmation.head === null} />
      ))}</ul>}
      {(result.skipped?.length ?? 0) > 0 && <p className="text-xs text-muted-foreground">
        {tr('tasks.checksSkipped', { checks: formatList(result.skipped!.map(({ task, id }) => `${taskLabel(task)} ${id}`)) })}
      </p>}
    </>}
    {query.error !== null && <ErrorLine error={query.error} />}
  </section>
}

function confirmationLabel({ state, head, waiting_for: wait }: Confirmation): string {
  const commit = head?.slice(0, 7)
  switch (state) {
    case 'none': return tr('tasks.noChecks')
    case 'running': return tr('tasks.shadowsIsRunningTheChecks')
    case 'passed': return commit === undefined ? tr('tasks.passed') : tr('tasks.passedAt', { commit })
    case 'not_passed': return commit === undefined ? tr('tasks.didNotPass') : tr('tasks.didNotPassAt', { commit })
    case 'waiting':
      if (wait?.kind === 'recheck') return tr('tasks.waitingForTheProjectRecheckToFinish')
      if (wait?.task == null) return tr('tasks.waitingForAQuietProject')
      return tr('tasks.waitingForSToFinish', { task: taskLabel(wait.task), kind: wait.kind })
  }
}
