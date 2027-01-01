// One job: the work going on behind the conversation: executors, the session's own tasks and rechecks.
import { formatList, tr } from '@/i18n'
import { useMutation, useQueries, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { cn } from 'cn'
import { Activity, ListChecks } from 'lucide-react'
import { useEffect, useState } from 'react'
import { plainModel } from '@/api/model-groups'
import { invalidateRuns, lastRecheckQuery, projectExecutionsQuery, stopAttempt, type AttemptState, type ProjectExecution } from '@/api/runs'
import { taskLabel } from '@/api/task-label'
import { plansQuery } from '@/api/workflows'
import { BackgroundTasks, duration, StopExecutor } from '@/app/conversation'
import { useThreadStream, type BackgroundTask } from '@/stream'
import { ErrorLine } from '../../error-line'
import { usePanels } from '../panels-context'
import { type Folds, Quiet, quietLink, Rows, rowButton, Section } from './section'

/** How many ended executors stay listed. */
const ENDED = 3
const STATES: Record<AttemptState, { label: string; dot: string }> = {
  running: { label: tr('panels.running2'), dot: 'bg-emerald-500 motion-safe:animate-pulse' },
  committed: { label: tr('panels.committed'), dot: 'bg-emerald-500/60' },
  stopped: { label: tr('panels.stopped'), dot: 'bg-faint-foreground' },
  interrupted: { label: tr('panels.interrupted'), dot: 'bg-warning' },
  failed: { label: tr('panels.failed'), dot: 'bg-destructive' },
}

export function TasksSection(props: { projectId: string; threadId?: string; folds: Folds }) {
  return props.threadId === undefined ? <Tasks {...props} /> : <ConversationTasks {...props} threadId={props.threadId} />
}

function ConversationTasks(props: { projectId: string; threadId: string; folds: Folds }) {
  const stream = useThreadStream(props.threadId, undefined, undefined, props.projectId)
  return <Tasks {...props} session={stream.tasks} />
}

/** The clock, ticking only while something runs. */
function useNow(running: boolean): number {
  const [now, setNow] = useState(() => Date.now())
  useEffect(() => {
    if (!running) return
    const timer = setInterval(() => setNow(Date.now()), 1000)
    return () => clearInterval(timer)
  }, [running])
  return now
}

function Tasks({ projectId, threadId, folds, session = [] }: {
  projectId: string; threadId?: string; folds: Folds; session?: readonly BackgroundTask[]
}) {
  const { open } = usePanels()
  const client = useQueryClient()
  const stop = useMutation({ mutationFn: stopAttempt, onSettled: () => invalidateRuns(client) })
  const executions = useQuery(projectExecutionsQuery(projectId))
  const plans = useQuery(plansQuery(projectId)).data ?? []
  const last = useQueries({ queries: plans.map(plan => lastRecheckQuery(plan.id)) })
  // One recheck may run the checks of many plans, and each of them names it as its last.
  const rechecks = last.flatMap(({ data: batch }, at) =>
    batch && batch.finished_at == null && last.findIndex(other => other.data?.recheck_id === batch.recheck_id) === at
      ? [{ batch, plans: plans.filter((_, plan) => last[plan]?.data?.recheck_id === batch.recheck_id) }] : [])
  const rows = executions.data ?? []
  const live = rows.filter(row => row.state === 'running')
  const listed: ProjectExecution[] = [...live, ...rows.filter(row => row.state !== 'running').slice(0, ENDED)]
  const running = live.length + rechecks.length + session.filter(task => task.state === 'running').length
  const now = useNow(live.length > 0)
  return (
    <Section id="tasks" title={tr('panels.backgroundTasks')} icon={Activity} folds={folds} holds={listed.length + rechecks.length + session.length > 0}
      summary={running > 0 ? <span className="text-success">{tr('panels.running', { running })}</span> : executions.data ? tr('panels.nothingRunning') : undefined}>
      {executions.isError && <div className="p-3"><ErrorLine error={executions.error} onRetry={() => void executions.refetch()} /></div>}
      {stop.error && <div className="p-3 pb-0"><ErrorLine error={stop.error} /></div>}
      <Rows>
        {listed.map(row => {
          const state = STATES[row.state]
          const end = row.ended_at == null ? now : Date.parse(row.ended_at)
          return (
            <li key={row.id} className="flex items-center">
              <button type="button" className={rowButton} onClick={() => open('executors', row)}>
                <span aria-hidden className={cn('mx-1 size-2 shrink-0 rounded-full', state.dot)} />
                <span className="min-w-0 flex-1">
                  <bdi className="block truncate text-[13px] font-medium">{taskLabel(row.task)} · {row.task_title ?? row.plan_title ?? tr('panels.task')}</bdi>
                  <span className="block truncate text-xs text-muted-foreground">
                    {state.label} · <bdi>{plainModel(row.model)}</bdi> · <span className="tabular-nums">{duration(Math.max(0, end - Date.parse(row.started_at)))}</span>
                  </span>
                </span>
              </button>
              {row.state === 'running' && <span className="pe-3"><StopExecutor task={row.task} busy={stop.isPending && stop.variables === row.id} stop={() => stop.mutate(row.id)} /></span>}
            </li>
          )
        })}
        {rechecks.map(({ plans, batch }) => (
          <li key={batch.recheck_id}>
            <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: plans[0]!.id }} search={{}} className={rowButton}>
              <ListChecks aria-hidden className="size-4 shrink-0 text-accent-line" />
              <span className="min-w-0 flex-1">
                <span className="block truncate text-[13px] font-medium">{tr('panels.recheckingDoneTasks')}</span>
                <bdi className="block truncate text-xs text-muted-foreground">{formatList(plans.map(plan => plan.title))}</bdi>
              </span>
              <span className="shrink-0 text-xs text-muted-foreground tabular-nums">{tr('panels.left', { unfinished: batch.counts.unfinished })}</span>
            </Link>
          </li>
        ))}
      </Rows>
      {threadId !== undefined && session.length > 0 && <div className="border-t border-border/60 p-3">
        <BackgroundTasks threadId={threadId} tasks={session} />
      </div>}
      {rows.length > listed.length && <Quiet><button type="button" className={quietLink} onClick={() => open('executors')}>{tr('panels.allExecutors')}</button></Quiet>}
      {executions.data !== undefined && listed.length + rechecks.length + session.length === 0 && <Quiet>{tr('panels.nothingRunsInTheBackground')}</Quiet>}
    </Section>
  )
}
