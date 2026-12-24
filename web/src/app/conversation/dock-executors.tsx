import { taskLabel } from '@/api/task-label'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { ArrowLeft, ChevronRight, SquareTerminal } from 'lucide-react'
import { useEffect } from 'react'
import { invalidateRuns, stopAttempt, projectExecutionsQuery, type AttemptState, type ProjectExecution } from '@/api/runs'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'
import { StopExecutor } from './stop-executor'
import { RunTab } from './executor-run'

const STATE_LABELS: Record<AttemptState, string> = {
  running: 'Running', committed: 'Committed', stopped: 'Stopped', interrupted: 'Interrupted', failed: 'Failed',
}

function executionLabel(row: ProjectExecution): string {
  const task = taskLabel(row.task)
  return `${row.task_title ? `${task} · ${row.task_title}` : task} · Attempt ${row.number}`
}

export function DockExecutors({ projectId, selected, onSelectAttempt }: {
  projectId: string
  selected: ProjectExecution | null
  onSelectAttempt: (next: ProjectExecution | null) => void
}) {
  const client = useQueryClient()
  const stop = useMutation({ mutationFn: stopAttempt, onSettled: () => invalidateRuns(client) })
  const executions = useQuery(projectExecutionsQuery(projectId))
  const latest = executions.data?.find(row => row.id === selected?.id)
  useEffect(() => {
    if (latest !== undefined && latest !== selected) onSelectAttempt(latest)
  }, [latest, onSelectAttempt, selected])

  if (selected !== null) {
    const row = latest ?? selected
    return (
      <section aria-label="Executor activity" className="flex min-h-0 flex-1 flex-col">
        <header className="flex shrink-0 items-center gap-2 border-b border-border p-3">
          <button type="button" aria-label="Back to executions" onClick={() => onSelectAttempt(null)}
            className="grid size-8 shrink-0 place-items-center rounded-md hover:bg-muted"
          ><ArrowLeft className="size-4" aria-hidden /></button>
          <div className="min-w-0 flex-1">
            <h2 className="truncate text-sm font-medium"><bdi>{executionLabel(row)}</bdi></h2>
            <p className="truncate text-xs text-muted-foreground"><bdi>{row.plan_title ?? 'Plan'}</bdi> · v{row.version}</p>
          </div>
          <span className="shrink-0 rounded-full bg-accent/20 px-2 py-1 text-xs">{STATE_LABELS[row.state]}</span>
          {row.state === 'running' && latest && <StopExecutor key={row.id} task={row.task}
            label="Stop executor" busy={stop.isPending} stop={() => stop.mutate(row.id)} />}
        </header>
        {stop.error && stop.variables === row.id && <ErrorLine error={stop.error} />}
        <RunTab key={row.id} attempt={{ ...row, effort: row.effort ?? null }} projectId={projectId} />
      </section>
    )
  }

  return (
    <section aria-label="Project executions" className="min-h-0 flex-1 overflow-y-auto p-3">
      <h2 className="mb-2 px-2 text-sm font-medium">Project executions</h2>
      {executions.isError && <div className="space-y-2 px-2">
        <ErrorLine error={executions.error} />
        <button type="button" className="rounded border border-border px-2 py-1 text-xs hover:bg-muted"
          onClick={() => void executions.refetch()} disabled={executions.isFetching}
        >Retry</button>
      </div>}
      {executions.isPending && <SkeletonContent label="Reading executions…" layout="detail" />}
      {executions.data?.length === 0 && <p className="px-2 text-sm text-muted-foreground">No executions yet.</p>}
      {executions.data?.map(row => (
        <button key={row.id} type="button" aria-label={executionLabel(row)} onClick={() => onSelectAttempt(row)}
          className="flex w-full items-center gap-2 rounded-lg px-2 py-2.5 text-start hover:bg-accent/20"
        >
          <SquareTerminal className="size-4 shrink-0 text-accent-line" aria-hidden />
          <span className="min-w-0 flex-1">
            <bdi className="block truncate text-sm font-medium">{executionLabel(row)}</bdi>
            <span className="block truncate text-xs text-muted-foreground"><bdi>{row.plan_title ?? 'Plan'}</bdi> · v{row.version} · {row.harness}</span>
          </span>
          <span className="shrink-0 text-xs text-muted-foreground">{STATE_LABELS[row.state]}</span>
          <ChevronRight className="size-3.5 shrink-0 text-faint-foreground" aria-hidden />
        </button>
      ))}
    </section>
  )
}
