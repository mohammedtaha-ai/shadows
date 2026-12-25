// One job: the project's executor runs beside its conversations, the running ones first.
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { cn } from 'cn'
import { LoaderCircle, SquareTerminal } from 'lucide-react'
import { projectExecutionsQuery } from '@/api/runs'
import { taskLabel } from '@/api/task-label'
import { UnreadLine } from '@/app/home'
import { SkeletonContent } from '@/components/ui/skeleton'
import { Ltr, useMessages } from '@/i18n'
import { sidebarMessages } from './messages'
import { NavFold } from './nav-item'
import { listRow } from './row-style'

const SHOWN = 8

export function ExecutorList({ projectId }: { projectId: string }) {
  const t = useMessages(sidebarMessages)
  const list = useQuery(projectExecutionsQuery(projectId))
  const runs = list.data
  if (list.isPending) return <SkeletonContent label={t('readingExecutors')} className="px-2.5" />
  const unread = <UnreadLine reads={[list]} words={t('executorsUnread')} className="px-2.5 py-1.5" />
  if (runs === undefined || runs.length === 0) return unread
  // Several attempts of one task are one line: its newest.
  const newest = runs.filter((run, index) => runs.findIndex(other => other.workflow_id === run.workflow_id && other.version === run.version && other.task === run.task) === index)
  const ordered = newest.sort((a, b) => Number(b.state === 'running') - Number(a.state === 'running')).slice(0, SHOWN)
  const running = ordered.filter(run => run.state === 'running').length
  return <>
    {unread}
    <NavFold label={running > 0 ? t('executorsRunning', { count: running }) : t('executors')} open={running > 0}>
      <ul className="space-y-0.5">
        {ordered.map(run => (
          <li key={run.id}>
            <Link to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task" activeProps={{ 'aria-current': 'page', className: listRow(true) }}
              params={{ projectId, workflowId: run.workflow_id, version: String(run.version), task: String(run.task) }} className={listRow(false)}>
              {run.state === 'running' ? <LoaderCircle role="img" aria-label={t('running')} className="size-4 text-accent-line motion-safe:animate-spin" />
                : <SquareTerminal aria-hidden className={cn('size-4', run.state === 'failed' ? 'text-destructive-foreground' : 'text-muted-foreground')} />}
              <span className="flex min-w-0 gap-1"><Ltr>{taskLabel(run.task)}</Ltr>{' · '}<span dir="auto" className="min-w-0 truncate">{run.task_title ?? run.plan_title ?? t('task')}</span></span>
            </Link>
          </li>
        ))}
      </ul>
    </NavFold>
  </>
}
