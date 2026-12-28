// One job: the project's executor runs in the side panel, and the one that is open.
import { tr } from '@/i18n'
import { taskLabel } from '@/api/task-label'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { ArrowLeft, ChevronRight, SquareTerminal } from 'lucide-react'
import { invalidateRuns, stopAttempt, projectExecutionsQuery, type AttemptState, type ProjectExecution } from '@/api/runs'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'
import { RunTab, StopExecutor } from '@/app/conversation'
import type { PanelProps } from './panel'

const STATE_LABELS: Record<AttemptState, string> = {
  running: tr('panels.running2'), committed: tr('panels.committed'), stopped: tr('panels.stopped'), interrupted: tr('panels.interrupted'), failed: tr('panels.failed'),
}

function executionLabel(row: ProjectExecution): string {
  const task = taskLabel(row.task)
  return tr('panels.attemptOf', { task: row.task_title ? `${task} · ${row.task_title}` : task, number: row.number })
}

export function ExecutorsPanel({ context: { projectId }, state, onState }: PanelProps<ProjectExecution>) {
  const selected = state ?? null
  const client = useQueryClient()
  const stop = useMutation({ mutationFn: stopAttempt, onSettled: () => invalidateRuns(client) })
  const executions = useQuery(projectExecutionsQuery(projectId))
  const latest = executions.data?.find(row => row.id === selected?.id)

  if (selected !== null) {
    const row = latest ?? selected
    return (
      <section aria-label={tr('panels.executorActivity')} className="flex min-h-0 flex-1 flex-col">
        <header className="flex shrink-0 items-center gap-2 border-b border-border p-3">
          <button type="button" aria-label={tr('panels.backToExecutions')} onClick={() => onState(undefined)}
            className="grid size-8 shrink-0 place-items-center rounded-md hover:bg-muted"
          ><ArrowLeft className="size-4" aria-hidden /></button>
          <div className="min-w-0 flex-1">
            <h2 className="truncate text-sm font-medium"><bdi>{executionLabel(row)}</bdi></h2>
            <p className="truncate text-xs text-muted-foreground"><bdi>{row.plan_title ?? tr('panels.plan')}</bdi> · v{row.version}</p>
          </div>
          <span className="shrink-0 rounded-full bg-accent/20 px-2 py-1 text-xs">{STATE_LABELS[row.state]}</span>
          {row.state === 'running' && latest && <StopExecutor key={row.id} task={row.task}
            label={tr('panels.stopExecutor')} busy={stop.isPending} stop={() => stop.mutate(row.id)} />}
        </header>
        {stop.error && stop.variables === row.id && <ErrorLine error={stop.error} />}
        <RunTab key={row.id} attempt={{ ...row, effort: row.effort ?? null }} projectId={projectId} />
      </section>
    )
  }

  return (
    <section aria-label={tr('panels.projectExecutions')} className="min-h-0 flex-1 overflow-y-auto p-3">
            {executions.isError && <div className="space-y-2 px-2">
        <ErrorLine error={executions.error} />
        <button type="button" className="rounded border border-border px-2 py-1 text-xs hover:bg-muted"
          onClick={() => void executions.refetch()} disabled={executions.isFetching}
        >{tr('panels.retry')}</button>
      </div>}
      {executions.isPending && <SkeletonContent label={tr('panels.readingExecutions')} layout="detail" />}
      {executions.data?.length === 0 && <p className="px-2 py-1 text-sm text-muted-foreground">{tr('panels.noExecutorHasRunYetStartOne')}</p>}
      {executions.data?.map(row => (
        <button key={row.id} type="button" aria-label={executionLabel(row)} onClick={() => onState(row)}
          className="flex w-full items-center gap-2 rounded-lg px-2 py-2.5 text-start hover:bg-accent/20"
        >
          <SquareTerminal className="size-4 shrink-0 text-accent-line" aria-hidden />
          <span className="min-w-0 flex-1">
            <bdi className="block truncate text-sm font-medium">{executionLabel(row)}</bdi>
            <span className="block truncate text-xs text-muted-foreground"><bdi>{row.plan_title ?? tr('panels.plan')}</bdi> · v{row.version} · {row.harness}</span>
          </span>
          <span className="shrink-0 text-xs text-muted-foreground">{STATE_LABELS[row.state]}</span>
          <ChevronRight className="size-3.5 shrink-0 text-faint-foreground" aria-hidden />
        </button>
      ))}
    </section>
  )
}
