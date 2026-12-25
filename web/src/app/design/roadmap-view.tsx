import { taskLabel } from '@/api/task-label'
import { SkeletonContent } from '@/components/ui/skeleton'
// Navigate outcomes without deriving completion from plan lifecycle.
import { Link } from '@tanstack/react-router'
import { useQuery, type UseQueryResult } from '@tanstack/react-query'
import { cn } from 'cn'
import { ChevronRight, CornerDownRight, Plus } from 'lucide-react'
import { useState } from 'react'
import { Nothing, Section } from '../home/section'
import { type Outcome } from '@/api/design'
import { outcomeQuery } from '@/api/design'
import { projectStateQuery, type OutcomeDelivery, type ProjectStateView } from '@/api/project-state'
import { Ltr, useMessages } from '@/i18n'
import { designMessages } from '../design-messages'
import { taskState } from '../task-state'
import { TaskStateMark } from '../task-state-mark'
import { accessText } from './status-text'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../error-line'
import { ReadLine } from '../read-line'
import { WaitingLink } from './waiting-link'
import { OutcomeEditor } from './outcome-editor'
import { useOutcomePages } from './use-outcome-pages'
export function RoadmapView({ projectId, selected }: { projectId: string; selected?: string }) {
  const t = useMessages(designMessages)
  const [destination, setDestination] = useState<Outcome | null>(null)
  const [creating, setCreating] = useState(false)
  const detail = useQuery({ ...outcomeQuery(projectId, selected ?? ''), enabled: selected !== undefined })
  const delivery = useQuery({ ...projectStateQuery(projectId, undefined, selected), enabled: selected !== undefined })
  const side = creating || selected !== undefined
  return <div className={cn('grid gap-6', side && 'lg:grid-cols-[minmax(220px,1fr)_2fr]')}>
    <section aria-label={t('roadmapOutcomes')} className="min-w-0 space-y-3">
      <div className="flex flex-wrap items-center gap-2">
        <Button size="lg" onClick={() => setCreating(true)}><Plus aria-hidden />{t('createOutcome')}</Button>
        {destination !== null && <span className="ms-auto flex items-center gap-2 text-xs text-muted-foreground">
          {t('destination', { destination: destination.content.title })}
          <Button size="xs" variant="ghost" onClick={() => setDestination(null)}>{t('useRoadmapRoot')}</Button>
        </span>}
      </div>
      <WaitingLink projectId={projectId} kind="roadmap" />
      <OutcomeBranch projectId={projectId} choose={setDestination} empty={t('noOutcomes')} />
      {!side && <p className="text-xs text-muted-foreground">{t('openOutcome')}</p>}
    </section>
    {side && <section className="min-w-0 space-y-4">
      {creating && <OutcomeEditor key="create" projectId={projectId} destination={destination} onCreated={() => setCreating(false)} />}
      {detail.isPending && selected && <SkeletonContent label={t('loadingOutcome')} layout="form" />}<ReadLine read={detail} />
      {detail.data !== undefined && <Link to="/projects/$projectId/new" params={{ projectId }}
        search={{ anchor: `outcome:${detail.data.outcome.id}` }}
        className="inline-flex text-sm text-accent-line hover:underline">{t('planFromHere')}</Link>}
      {selected !== undefined && detail.data && <OutcomeTasks projectId={projectId} read={delivery} />}
      {detail.data && <OutcomeEditor key={selected} projectId={projectId} saved={detail.data} destination={destination} />}
      {detail.data && selected && <section aria-label={t('selectedOutcomeChildren')}><Section title={t('children')}><OutcomeBranch key={selected} projectId={projectId} parent={selected} choose={setDestination} /></Section></section>}
    </section>}
  </div>
}
/** Task progress of the plans serving the selected outcome, as State reports it. It says nothing of acceptance. */
function OutcomeTasks({ projectId, read }: { projectId: string; read: UseQueryResult<ProjectStateView> }) {
  const t = useMessages(designMessages)
  const outcome: OutcomeDelivery | null | undefined = read.data?.outcome
  return <section aria-label={t('relatedTasks')} className="space-y-2">
    <h3 className="text-sm font-medium">{t('relatedTasks')}</h3>
    {read.isPending && <SkeletonContent label={t('loadingRelatedTasks')} />}
    <ReadLine read={read} />
    {outcome != null && <>
      <p className="text-xs text-muted-foreground">{t('tasksProgress', { done: outcome.tasks.done, total: outcome.tasks.total, started: outcome.tasks.started, notStarted: outcome.tasks.not_started })}</p>
      {outcome.plans.length === 0 && <p className="text-xs text-muted-foreground">{t('noPlanServes')}</p>}
      {outcome.plans.map(({ plan, tasks }) => {
        const target = plan.workflow_id ?? plan.draft
        return <div key={plan.plan_id} className="space-y-1 text-xs">
          {target !== null
            ? <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: target }} dir="auto" className="text-sm font-medium text-accent-line hover:underline">{plan.title}</Link>
            : <span dir="auto" className="text-sm font-medium">{plan.title}</span>}
          {plan.workflow_id === null && <span className="ms-2 text-muted-foreground">{t('draft')}</span>}
          {plan.workflow_id !== null && <ul className="space-y-0.5">{tasks.map(task => <li key={task.number} className="flex flex-wrap gap-x-2">
            <Link to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task"
              params={{ projectId, workflowId: plan.workflow_id!, version: String(plan.version), task: String(task.number) }}
              className="text-accent-line hover:underline"><Ltr>{taskLabel(task.number)}</Ltr> <bdi>{task.title}</bdi></Link>
            <TaskStateMark state={taskState(task)} />
            {task.access != null && <span className="text-muted-foreground">{accessText(task.access, t)}</span>}
          </li>)}</ul>}
        </div>
      })}
      {outcome.plans_more > 0 && <p className="text-xs text-muted-foreground">{t('morePlans', { count: outcome.plans_more })}</p>}
    </>}
  </section>
}
function OutcomeBranch({ projectId, parent, choose, empty }: { projectId: string; parent?: string; choose: (outcome: Outcome) => void; empty?: string }) {
  const t = useMessages(designMessages)
  const branch = useOutcomePages(projectId, parent)
  return <div className="space-y-2">{branch.pending && <SkeletonContent label={t('loadingOutcomes')} />}
    {empty !== undefined && !branch.pending && !branch.error && branch.items.length === 0 && <Nothing>{empty}</Nothing>}
    {branch.items.map(o => <OutcomeRow key={o.id} projectId={projectId} outcome={o} choose={choose} />)}
    {branch.next && <Button size="sm" variant="secondary" disabled={branch.loading} onClick={() => void branch.more()}>{t('loadMore')}</Button>}{branch.error && <ErrorLine error={branch.error} onRetry={branch.again} />}
  </div>
}
function OutcomeRow({ projectId, outcome, choose }: { projectId: string; outcome: Outcome; choose: (outcome: Outcome) => void }) {
  const t = useMessages(designMessages)
  const [expanded, setExpanded] = useState(false)
  return <div><div className="flex items-center gap-2 rounded-xl border border-border bg-card px-3 py-2 text-sm">
    <Button size="icon-sm" variant="ghost" aria-label={t(expanded ? 'collapseRow' : 'expandRow', { title: outcome.content.title })} onClick={() => setExpanded(!expanded)}>
      <ChevronRight aria-hidden className={cn('rtl:rotate-180', expanded && 'rotate-90 rtl:rotate-90')} /></Button>
    <Link to="/projects/$projectId/workspace" params={{ projectId }} search={{ view: 'roadmap', outcome: outcome.id }} className="min-w-0 flex-1 font-medium hover:underline" dir="auto">{outcome.content.title}</Link>
    <Button size="icon-sm" variant="ghost" aria-label={t('destinationOf', { title: outcome.content.title })} title={t('useAsDestination')} onClick={() => choose(outcome)}><CornerDownRight aria-hidden className="rtl:-scale-x-100" /></Button>
  </div>{expanded && <div className="ms-4 mt-2 border-s border-border ps-2"><OutcomeBranch projectId={projectId} parent={outcome.id} choose={choose} /></div>}</div>
}
