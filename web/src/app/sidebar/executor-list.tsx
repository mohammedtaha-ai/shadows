// One job: the project's executor runs beside its conversations, the running ones first.
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { projectExecutionsQuery } from '@/api/runs'
import { taskLabel } from '@/api/task-label'
import { dayAt, StandingMark, useStanding } from '@/app/home'
import { ReadLine } from '@/app/read-line'
import { ATTEMPT_LOOK, useAttemptWord } from '@/app/task-state'
import { LookIcon } from '@/app/task-state-mark'
import { SkeletonContent } from '@/components/ui/skeleton'
import { Ltr, useMessages } from '@/i18n'
import { sidebarMessages } from './messages'
import { NavFold } from './nav-item'
import { listRow } from './row-style'

const SHOWN = 8

export function ExecutorList({ projectId }: { projectId: string }) {
  const t = useMessages(sidebarMessages)
  const word = useAttemptWord()
  const { day } = useStanding(projectId)
  const list = useQuery(projectExecutionsQuery(projectId))
  const runs = list.data
  if (list.isPending) return <SkeletonContent label={t('readingExecutors')} className="px-2.5" />
  const unread = <ReadLine read={list} unread={t('executorsUnread')} narrow className="px-2.5 py-1.5" />
  if (runs === undefined || runs.length === 0) return unread
  // Several attempts of one task are one line: its newest.
  const newest = runs.filter((run, index) => runs.findIndex(other => other.workflow_id === run.workflow_id && other.version === run.version && other.task === run.task) === index)
  const ordered = newest.sort((a, b) => Number(b.state === 'running') - Number(a.state === 'running')).slice(0, SHOWN)
  const running = ordered.filter(run => run.state === 'running').length
  return <>
    {unread}
    <NavFold label={running > 0 ? t('executorsRunning', { count: running }) : t('executors')} open={running > 0}>
      <ul className="space-y-0.5">
        {ordered.map(run => {
          // Its icon tells its state; only what it asks of the person is told beside it.
          const asks = day && { ...dayAt(day, at => at.thread_id === run.thread_id), stopped: [], working: [] }
          return (
            <li key={run.id}>
              <Link to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task" activeProps={{ 'aria-current': 'page', className: listRow(true) }}
                params={{ projectId, workflowId: run.workflow_id, version: String(run.version), task: String(run.task) }} className={listRow(false)}>
                <LookIcon look={ATTEMPT_LOOK[run.state]} name={word(run.state)} className="size-4" />
                <span className="shrink-0 text-muted-foreground"><Ltr>{taskLabel(run.task)}</Ltr></span>
                <span dir="auto" className="min-w-0 truncate">{run.task_title ?? run.plan_title ?? t('task')}</span>
                {asks && <StandingMark of={asks} className="ms-auto" />}
              </Link>
            </li>
          )
        })}
      </ul>
    </NavFold>
  </>
}
