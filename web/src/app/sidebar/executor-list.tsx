// One job: the project's executor runs beside its conversations, the running ones first.
import { tr } from '@/i18n'
import { taskLabel } from '@/api/task-label'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { cn } from 'cn'
import { LoaderCircle, SquareTerminal } from 'lucide-react'
import { projectExecutionsQuery } from '@/api/runs'
import { NavFold } from './nav-item'
import { navLink } from './nav-row'

const SHOWN = 8

export function ExecutorList({ projectId }: { projectId: string }) {
  const runs = useQuery(projectExecutionsQuery(projectId)).data
  if (runs === undefined || runs.length === 0) return null
  // Several attempts of one task are one line: its newest.
  const newest = runs.filter((run, index) => runs.findIndex(other => other.workflow_id === run.workflow_id && other.version === run.version && other.task === run.task) === index)
  const ordered = newest.sort((a, b) => Number(b.state === 'running') - Number(a.state === 'running')).slice(0, SHOWN)
  const running = ordered.filter(run => run.state === 'running').length
  return (
    <NavFold quiet label={running > 0 ? tr('shell.executorsRunning', { running }) : tr('shell.executors')} open={running > 0}>
      <ul className="space-y-px">
        {ordered.map(run => (
          <li key={run.id}>
            <Link to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task" activeProps={{ 'aria-current': 'page' }}
              params={{ projectId, workflowId: run.workflow_id, version: String(run.version), task: String(run.task) }} className={navLink}>
              {run.state === 'running' ? <LoaderCircle aria-label={tr('shell.running')} className="size-4 shrink-0 text-accent-line motion-safe:animate-spin" />
                : <SquareTerminal aria-hidden className={cn('size-4 shrink-0', run.state === 'failed' && 'text-destructive-foreground')} />}
              <span dir="auto" className="min-w-0 flex-1 truncate text-lead">{taskLabel(run.task)} · {run.task_title ?? run.plan_title ?? tr('shell.task')}</span>
            </Link>
          </li>
        ))}
      </ul>
    </NavFold>
  )
}
