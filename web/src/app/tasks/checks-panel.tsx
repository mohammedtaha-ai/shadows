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
  return <section aria-label="Checks" className="space-y-2 border-t border-border pt-3">
    <h3 className="text-sm font-semibold">Checks</h3>
    {result === undefined ? query.error === null && <SkeletonContent label="Reading the checks…" layout="detail" /> : <>
      <p role="status" className="text-xs text-muted-foreground">{confirmationLabel(result.confirmation)}</p>
      {result.checks.length > 0 && <ul className="space-y-2">{result.checks.map((check) => (
        <CheckRow key={`${check.for_task}:${check.id}`} check={check} showHeadRange={result.confirmation.head === null} />
      ))}</ul>}
    </>}
    {query.error !== null && <ErrorLine error={query.error} />}
  </section>
}

function confirmationLabel({ state, head, waiting_for: wait }: Confirmation): string {
  const at = head === null ? '' : ` at ${head.slice(0, 7)}`
  switch (state) {
    case 'none': return 'No checks'
    case 'running': return 'Shadows is running the checks'
    case 'passed': return `Passed${at}`
    case 'not_passed': return `Did not pass${at}`
    case 'waiting':
      if (wait?.kind === 'recheck') return 'Waiting for the project recheck to finish'
      if (wait?.task == null) return 'Waiting for a quiet project'
      return `Waiting for ${taskLabel(wait.task)}'s ${wait.kind} to finish`
  }
}
