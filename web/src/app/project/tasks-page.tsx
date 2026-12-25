// One job: the tasks of every open plan in one list, each with how far it is.
import { taskLabel } from '@/api/task-label'
import { useQuery } from '@tanstack/react-query'
import { Link, getRouteApi } from '@tanstack/react-router'
import { cn } from 'cn'
import { Circle, CircleAlert, CircleCheck, CircleDashed, CircleDot, CircleStop, LoaderCircle, type LucideIcon } from 'lucide-react'
import { useState } from 'react'
import { planProgressQuery, planQuery, plansQuery, type PlanListing, type TaskProgress } from '@/api/workflows'
import { UnreadLine } from '@/app/home'
import { Rows, rowClass } from '@/app/home/section'
import { useStateLabel } from '@/app/workflows/plan-state'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ProjectPageFrame } from './page-frame'
import { PlanProgressBar } from './plan-progress'
import { Ltr, useMessages } from '@/i18n'
import { projectMessages } from './messages'

const route = getRouteApi('/projects/$projectId/tasks')
const FILTERS = [['open', 'filterOpen'], ['done', 'filterDone'], ['all', 'filterAll']] as const
type Filter = (typeof FILTERS)[number][0]

interface Look { label: keyof typeof projectMessages.en; Icon: LucideIcon; className: string }
const UNREAD: Look = { label: 'lookUnread', Icon: CircleDashed, className: 'text-faint-foreground' }

function look(row: TaskProgress | undefined): Look {
  if (row?.done) return { label: 'lookDone', Icon: CircleCheck, className: 'text-success' }
  switch (row?.state) {
    case 'running': return { label: 'lookRunning', Icon: LoaderCircle, className: 'text-accent-line motion-safe:animate-spin' }
    case 'committed': return { label: 'lookReview', Icon: CircleDot, className: 'text-accent-line' }
    case 'failed': return { label: 'lookFailed', Icon: CircleAlert, className: 'text-destructive-foreground' }
    case 'stopped': case 'interrupted': return { label: row.state === 'stopped' ? 'lookStopped' : 'lookInterrupted', Icon: CircleStop, className: 'text-warning' }
    default: return { label: 'lookNotStarted', Icon: Circle, className: 'text-faint-foreground' }
  }
}

export function TasksPage() {
  const t = useMessages(projectMessages)
  const { projectId } = route.useParams()
  const plans = useQuery(plansQuery(projectId))
  const [filter, setFilter] = useState<Filter>('open')
  return (
    <ProjectPageFrame projectId={projectId} page="tasks" actions={
      <div role="group" aria-label={t('show')} className="flex rounded-lg border border-border bg-card p-0.5">
        {FILTERS.map(([id, label]) => <button key={id} type="button" aria-pressed={filter === id} onClick={() => setFilter(id)}
          className={cn('rounded-md px-3 py-1 text-xs font-medium outline-none focus-visible:ring-3 focus-visible:ring-ring/50',
            filter === id ? 'bg-accent text-accent-foreground' : 'text-muted-foreground hover:text-foreground')}>{t(label)}</button>)}
      </div>
    }>
      <UnreadLine reads={[plans]} />
      {plans.isPending && <SkeletonContent label={t('readingTasks')} />}
      {plans.data?.length === 0 && <p className="text-sm text-muted-foreground">{t('noTasks')}</p>}
      {plans.data?.map(plan => <PlanTasks key={plan.id} projectId={projectId} plan={plan} filter={filter} />)}
    </ProjectPageFrame>
  )
}

function PlanTasks({ projectId, plan: listing, filter }: { projectId: string; plan: PlanListing; filter: Filter }) {
  const t = useMessages(projectMessages)
  const stateLabel = useStateLabel()
  const plan = useQuery(planQuery(listing.id))
  const progress = useQuery(planProgressQuery(listing.id, listing.version))
  const rowOf = (task: number) => progress.data?.find(row => row.task === task)
  // Without its progress no task is known to be done or not: "Done" can list none, and the
  // other two list them all, each saying its progress was not read.
  const known = progress.data !== undefined
  const tasks = known || filter !== 'done'
    ? plan.data?.tasks.filter(task => filter === 'all' || !known || (rowOf(task.number)?.done === true) === (filter === 'done'))
    : undefined
  return (
    <section aria-label={listing.title} className="space-y-2.5">
      <header className="flex items-center gap-3">
        <h2 dir="auto" className="min-w-0 truncate text-sm font-semibold">
          <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: listing.id }} className="hover:underline">{listing.title}</Link>
        </h2>
        <span className="text-xs text-muted-foreground">{stateLabel(listing)}</span>
        <span className="ms-auto"><PlanProgressBar plan={listing} /></span>
      </header>
      <UnreadLine reads={[plan, progress]} />
      {(plan.isPending || (filter === 'done' && progress.isPending)) && <SkeletonContent label={t('readingPlanTasks')} />}
      {tasks?.length === 0 && <p className="text-sm text-muted-foreground">{filter === 'done' ? t('nothingDone') : t('nothingLeft')}</p>}
      {tasks !== undefined && tasks.length > 0 && <Rows>{tasks.map(task => {
        const { label, Icon, className } = known ? look(rowOf(task.number)) : UNREAD
        const content = <>
          <Icon aria-hidden className={cn('size-4 shrink-0', className)} />
          <span className="min-w-8 shrink-0 font-mono text-xs text-muted-foreground"><Ltr>{taskLabel(task.number)}</Ltr></span>
          <span dir="auto" className="min-w-0 truncate text-sm">{task.title}</span>
          <span className="ms-auto shrink-0 text-xs text-muted-foreground">{t(label)}</span>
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
