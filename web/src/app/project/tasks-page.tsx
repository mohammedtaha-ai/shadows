// One job: the tasks of every open plan in one list, each with how far it is.
import { tr } from '@/i18n'
import { taskLabel } from '@/api/task-label'
import { useQuery } from '@tanstack/react-query'
import { Link, getRouteApi } from '@tanstack/react-router'
import { cn } from 'cn'
import { Circle, CircleAlert, CircleCheck, CircleDot, CircleStop, LoaderCircle } from 'lucide-react'
import { useState } from 'react'
import { planProgressQuery, planQuery, plansQuery, type PlanListing, type TaskProgress } from '@/api/workflows'
import { Rows, rowClass } from '@/app/home/section'
import { stateLabel } from '@/app/workflows/plan-state'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'
import { ProjectPageFrame } from './page-frame'
import { PlanProgressBar } from './plan-progress'

const route = getRouteApi('/projects/$projectId/tasks')
const FILTERS = [['open', tr('project.openTasks')], ['done', tr('project.doneTasks')], ['all', tr('project.all')]] as const
type Filter = (typeof FILTERS)[number][0]

function look(row: TaskProgress | undefined) {
  if (row?.done) return { label: tr('project.done'), Icon: CircleCheck, className: 'text-success' }
  switch (row?.state) {
    case 'running': return { label: tr('project.running'), Icon: LoaderCircle, className: 'text-accent-line motion-safe:animate-spin' }
    case 'committed': return { label: tr('project.waitsForReview'), Icon: CircleDot, className: 'text-accent-line' }
    case 'failed': return { label: tr('project.failed'), Icon: CircleAlert, className: 'text-destructive-foreground' }
    case 'stopped': case 'interrupted': return { label: row.state === 'stopped' ? tr('project.stopped') : tr('project.interrupted'), Icon: CircleStop, className: 'text-warning' }
    default: return { label: tr('project.notStarted'), Icon: Circle, className: 'text-faint-foreground' }
  }
}

export function TasksPage() {
  const { projectId } = route.useParams()
  const plans = useQuery(plansQuery(projectId))
  const [filter, setFilter] = useState<Filter>('open')
  return (
    <ProjectPageFrame projectId={projectId} page="tasks" actions={
      <div role="group" aria-label={tr('project.show')} className="flex rounded-lg border border-border bg-card p-0.5">
        {FILTERS.map(([id, label]) => <button key={id} type="button" aria-pressed={filter === id} onClick={() => setFilter(id)}
          className={cn('rounded-md px-3 py-1 text-xs font-medium outline-none focus-visible:ring-3 focus-visible:ring-ring/50',
            filter === id ? 'bg-accent text-accent-foreground' : 'text-muted-foreground hover:text-foreground')}>{label}</button>)}
      </div>
    }>
      {plans.error !== null && <ErrorLine error={plans.error} />}
      {plans.isPending && <SkeletonContent label={tr('project.readingTheTasks')} />}
      {plans.data?.length === 0 && <p className="text-sm text-muted-foreground">{tr('project.noPlanYetSoNoTasks')}</p>}
      {plans.data?.map(plan => <PlanTasks key={plan.id} projectId={projectId} plan={plan} filter={filter} />)}
    </ProjectPageFrame>
  )
}

function PlanTasks({ projectId, plan: listing, filter }: { projectId: string; plan: PlanListing; filter: Filter }) {
  const plan = useQuery(planQuery(listing.id))
  const progress = useQuery(planProgressQuery(listing.id, listing.version))
  const rowOf = (task: number) => progress.data?.find(row => row.task === task)
  const tasks = plan.data?.tasks.filter(task => filter === 'all' || (rowOf(task.number)?.done === true) === (filter === 'done'))
  return (
    <section aria-label={listing.title} className="space-y-2.5">
      <header className="flex items-center gap-3">
        <h2 className="min-w-0 truncate text-sm font-semibold">
          <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: listing.id }} className="hover:underline"><bdi>{listing.title}</bdi></Link>
        </h2>
        <span className="text-xs text-muted-foreground">{stateLabel(listing)}</span>
        <span className="ms-auto"><PlanProgressBar plan={listing} /></span>
      </header>
      {(plan.error ?? progress.error) !== null && <ErrorLine error={(plan.error ?? progress.error)!} />}
      {plan.isPending && <SkeletonContent label={tr('project.readingThePlansTasks')} />}
      {tasks?.length === 0 && <p className="text-sm text-muted-foreground">{filter === 'done' ? tr('project.nothingDoneYet') : tr('project.nothingLeftToDo')}</p>}
      {tasks !== undefined && tasks.length > 0 && <Rows>{tasks.map(task => {
        const { label, Icon, className } = look(rowOf(task.number))
        const content = <>
          <Icon aria-hidden className={cn('size-4 shrink-0', className)} />
          <span className="w-8 shrink-0 font-mono text-xs text-muted-foreground">{taskLabel(task.number)}</span>
          <span dir="auto" className="min-w-0 flex-1 truncate text-lead text-sm">{task.title}</span>
          <span className="shrink-0 text-xs text-muted-foreground">{label}</span>
        </>
        return <li key={task.id}>
          {/* Only an approved version's tasks have a page to run them on; a draft's are read in the plan. */}
          {listing.state === 'Frozen'
            ? <Link to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task" className={rowClass}
              params={{ projectId, workflowId: listing.id, version: String(listing.version), task: String(task.number) }}>{content}</Link>
            : <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: listing.id }} className={rowClass}
              search={{ task: task.number, selected: task.number }}>{content}</Link>}
        </li>
      })}</Rows>}
    </section>
  )
}
