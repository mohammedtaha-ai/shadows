import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { ArrowLeft, ChevronRight, SquareTerminal } from 'lucide-react'
import { useEffect } from 'react'
import { invalidateRuns, stopAttempt, projectExecutionsQuery, type AttemptState, type ProjectExecution } from '@/api/runs'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { conversationMessages } from './conversation-messages'
import { StopExecutor } from './stop-executor'
import { RunTab } from './executor-run'

const STATE_KEYS = {
  running: 'attemptRunning', committed: 'attemptCommitted', stopped: 'attemptStopped', interrupted: 'attemptInterrupted', failed: 'attemptFailed',
} as const satisfies Record<AttemptState, string>

type Say = (key: 'attemptNumber', values: { number: number }) => string

function executionLabel(row: ProjectExecution, t: Say): string {
  const task = `T${row.task}`
  return `${row.task_title ? `${task} · ${row.task_title}` : task} · ${t('attemptNumber', { number: row.number })}`
}

export function DockExecutors({ projectId, selected, onSelectAttempt }: {
  projectId: string
  selected: ProjectExecution | null
  onSelectAttempt: (next: ProjectExecution | null) => void
}) {
  const t = useMessages(conversationMessages)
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
      <section aria-label={t('executorActivity')} className="flex min-h-0 flex-1 flex-col">
        <header className="flex shrink-0 items-center gap-2 border-b border-border p-3">
          <button type="button" aria-label={t('backToExecutions')} onClick={() => onSelectAttempt(null)}
            className="grid size-8 shrink-0 place-items-center rounded-md hover:bg-muted"
          ><ArrowLeft className="rtl:-scale-x-100 size-4" aria-hidden /></button>
          <div className="min-w-0 flex-1">
            <h2 className="truncate text-sm font-medium"><bdi>{executionLabel(row, t)}</bdi></h2>
            <p className="truncate text-xs text-muted-foreground"><bdi>{row.plan_title ?? t('plan')}</bdi> · v{row.version}</p>
          </div>
          <span className="shrink-0 rounded-full bg-accent/20 px-2 py-1 text-xs">{t(STATE_KEYS[row.state])}</span>
          {row.state === 'running' && latest && <StopExecutor key={row.id} task={row.task}
            label={t('stopExecutor')} busy={stop.isPending} stop={() => stop.mutate(row.id)} />}
        </header>
        {stop.error && stop.variables === row.id && <ErrorLine error={stop.error} />}
        <RunTab key={row.id} attempt={{ ...row, effort: row.effort ?? null }} projectId={projectId} />
      </section>
    )
  }

  return (
    <section aria-label={t('projectExecutions')} className="min-h-0 flex-1 overflow-y-auto p-3">
      <h2 className="mb-2 px-2 text-sm font-medium">{t('projectExecutions')}</h2>
      {executions.isError && <div className="space-y-2 px-2">
        <ErrorLine error={executions.error} />
        <button type="button" className="rounded border border-border px-2 py-1 text-xs hover:bg-muted"
          onClick={() => void executions.refetch()} disabled={executions.isFetching}
        >{t('retry')}</button>
      </div>}
      {executions.isPending && <SkeletonContent label={t('readingExecutions')} layout="detail" />}
      {executions.data?.length === 0 && <p className="px-2 text-sm text-muted-foreground">{t('noExecutions')}</p>}
      {executions.data?.map(row => (
        <button key={row.id} type="button" aria-label={executionLabel(row, t)} onClick={() => onSelectAttempt(row)}
          className="flex w-full items-center gap-2 rounded-lg px-2 py-2.5 text-start hover:bg-accent/20"
        >
          <SquareTerminal className="size-4 shrink-0 text-accent-line" aria-hidden />
          <span className="min-w-0 flex-1">
            <bdi className="block truncate text-sm font-medium">{executionLabel(row, t)}</bdi>
            <span className="block truncate text-xs text-muted-foreground"><bdi>{row.plan_title ?? t('plan')}</bdi> · v{row.version} · {row.harness}</span>
          </span>
          <span className="shrink-0 text-xs text-muted-foreground">{t(STATE_KEYS[row.state])}</span>
          <ChevronRight className="rtl:-scale-x-100 size-3.5 shrink-0 text-faint-foreground" aria-hidden />
        </button>
      ))}
    </section>
  )
}
