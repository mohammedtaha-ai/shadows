// One job: the project's executor runs in the side panel, and the one that is open.
import { taskLabel } from '@/api/task-label'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { ArrowLeft, ChevronRight } from 'lucide-react'
import { invalidateRuns, stopAttempt, projectExecutionsQuery, type ProjectExecution } from '@/api/runs'
import { SkeletonContent } from '@/components/ui/skeleton'
import { Ltr, useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { ATTEMPT_LOOK, useAttemptWord } from '../task-state'
import { AttemptMark, LookIcon } from '../task-state-mark'
import { RunTab, StopExecutor } from '@/app/conversation'
import { RunWhere } from '@/app/works'
import { conversationMessages } from '../conversation/conversation-messages'
import type { PanelProps } from './panel'

/** The label and the title take their directions apart: as one text, an Arabic title would be laid out from the label's side. */
function TaskName({ of: row }: { of: ProjectExecution }) {
  return <span className="flex min-w-0 gap-1.5 text-sm font-medium">
    <span className="shrink-0 text-muted-foreground"><Ltr>{taskLabel(row.task)}</Ltr></span>
    {row.task_title && <bdi dir="auto" title={row.task_title} className="min-w-0 truncate">{row.task_title}</bdi>}
  </span>
}

export function ExecutorsPanel({ context: { projectId }, state, onState }: PanelProps<ProjectExecution>) {
  const t = useMessages(conversationMessages)
  const word = useAttemptWord()
  const under = (row: ProjectExecution) => <>
    <bdi>{row.plan_title ?? t('plan')}</bdi> · <Ltr>{`v${row.version}`}</Ltr> · {t('attemptNumber', { number: row.number })}
  </>
  const selected = state ?? null
  const client = useQueryClient()
  const stop = useMutation({ mutationFn: stopAttempt, onSettled: () => invalidateRuns(client) })
  const executions = useQuery(projectExecutionsQuery(projectId))
  const latest = executions.data?.find(row => row.id === selected?.id)

  if (selected !== null) {
    const row = latest ?? selected
    return (
      <section aria-label={t('executorActivity')} className="flex min-h-0 flex-1 flex-col">
        <header className="flex shrink-0 items-center gap-2 border-b border-border p-3">
          <button type="button" aria-label={t('backToExecutions')} onClick={() => onState(undefined)}
            className="grid size-8 shrink-0 place-items-center rounded-md hover:bg-muted"
          ><ArrowLeft className="rtl:-scale-x-100 size-4" aria-hidden /></button>
          <div className="min-w-0 flex-1">
            <h2><TaskName of={row} /></h2>
            <p className="truncate text-xs text-muted-foreground">{under(row)}</p>
          </div>
          <span className="shrink-0"><AttemptMark state={row.state} /></span>
          {row.state === 'running' && latest && <StopExecutor key={row.id} task={row.task}
            label={t('stopExecutor')} busy={stop.isPending} stop={() => stop.mutate(row.id)} />}
        </header>
        {stop.error && stop.variables === row.id && <ErrorLine error={stop.error} />}
        <RunWhere projectId={projectId} attemptId={row.id} />
        <RunTab key={row.id} attempt={{ ...row, effort: row.effort ?? null }} projectId={projectId} />
      </section>
    )
  }

  return (
    <section aria-label={t('projectExecutions')} className="min-h-0 flex-1 overflow-y-auto p-3">
      {executions.isError && <div className="space-y-2 px-2">
        <ErrorLine error={executions.error} />
        <button type="button" className="rounded border border-border px-2 py-1 text-xs hover:bg-muted"
          onClick={() => void executions.refetch()} disabled={executions.isFetching}
        >{t('retry')}</button>
      </div>}
      {executions.isPending && <SkeletonContent label={t('readingExecutions')} layout="detail" />}
      {executions.data?.length === 0 && <p className="px-2 py-1 text-sm text-muted-foreground">{t('noExecutions')}</p>}
      {executions.data?.map(row => (
        <button key={row.id} type="button" onClick={() => onState(row)}
          aria-label={[taskLabel(row.task), row.task_title, t('attemptNumber', { number: row.number }), word(row.state)].filter(Boolean).join(' · ')}
          className="flex w-full items-center gap-2 rounded-lg px-2 py-2.5 text-start outline-none hover:bg-accent/20 focus-visible:ring-2 focus-visible:ring-ring"
        >
          <LookIcon look={ATTEMPT_LOOK[row.state]} className="size-4" />
          <span className="min-w-0 flex-1">
            <TaskName of={row} />
            <span className="block truncate text-xs text-muted-foreground">{under(row)} · <Ltr>{row.harness}</Ltr></span>
          </span>
          <span className="shrink-0 text-xs text-muted-foreground">{word(row.state)}</span>
          <ChevronRight className="rtl:-scale-x-100 size-3.5 shrink-0 text-faint-foreground" aria-hidden />
        </button>
      ))}
    </section>
  )
}
