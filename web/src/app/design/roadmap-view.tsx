import { tr } from '@/i18n'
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
import { accessLabel, projectStateQuery, taskStatusLabel, type OutcomeDelivery, type ProjectStateView } from '@/api/project-state'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../error-line'
import { WaitingLink } from './waiting-link'
import { OutcomeEditor } from './outcome-editor'
import { useOutcomePages } from './use-outcome-pages'
export function RoadmapView({ projectId, selected }: { projectId: string; selected?: string }) {
  const [destination, setDestination] = useState<Outcome | null>(null)
  const [creating, setCreating] = useState(false)
  const detail = useQuery({ ...outcomeQuery(projectId, selected ?? ''), enabled: selected !== undefined })
  const delivery = useQuery({ ...projectStateQuery(projectId, undefined, selected), enabled: selected !== undefined })
  const side = creating || selected !== undefined
  return <div className={cn('grid gap-6', side && 'lg:grid-cols-[minmax(220px,1fr)_2fr]')}>
    <section aria-label={tr('design.roadmapOutcomes')} className="min-w-0 space-y-3">
      <div className="flex flex-wrap items-center gap-2">
        <Button size="lg" onClick={() => setCreating(true)}><Plus aria-hidden />{tr('design.createOutcome')}</Button>
        {destination !== null && <span className="ms-auto flex items-center gap-2 text-xs text-muted-foreground">
          {tr('design.destination', { content: destination.content.title })}
          <Button size="xs" variant="ghost" onClick={() => setDestination(null)}>{tr('design.useRoadmapRoot')}</Button>
        </span>}
      </div>
      <WaitingLink projectId={projectId} kind="roadmap" />
      <OutcomeBranch projectId={projectId} choose={setDestination} empty={tr('design.noOutcomeYetCreateOneOrAsk')} />
      {!side && <p className="text-xs text-muted-foreground">{tr('design.openAnOutcomeToDefineItsResult')}</p>}
    </section>
    {side && <section className="min-w-0 space-y-4">
      {creating && <OutcomeEditor key="create" projectId={projectId} destination={destination} onCreated={() => setCreating(false)} />}
      {detail.isPending && selected && <SkeletonContent label={tr('design.loadingOutcome')} layout="form" />}{detail.error && <ErrorLine error={detail.error} />}
      {detail.data !== undefined && <Link to="/projects/$projectId/new" params={{ projectId }}
        search={{ anchor: `outcome:${detail.data.outcome.id}` }}
        className="inline-flex text-sm text-accent-line hover:underline">{tr('design.planFromHere')}</Link>}
      {selected !== undefined && detail.data && <OutcomeTasks projectId={projectId} read={delivery} />}
      {detail.data && <OutcomeEditor key={selected} projectId={projectId} saved={detail.data} destination={destination} />}
      {detail.data && selected && <section aria-label={tr('design.selectedOutcomeChildren')}><Section title={tr('design.children')}><OutcomeBranch key={selected} projectId={projectId} parent={selected} choose={setDestination} /></Section></section>}
    </section>}
  </div>
}
/** Task progress of the plans serving the selected outcome, as State reports it. It says nothing of acceptance. */
function OutcomeTasks({ projectId, read }: { projectId: string; read: UseQueryResult<ProjectStateView> }) {
  const outcome: OutcomeDelivery | null | undefined = read.data?.outcome
  return <section aria-label={tr('design.relatedTasks')} className="space-y-2">
    <h3 className="text-sm font-medium">{tr('design.relatedTasks')}</h3>
    {read.isPending && <SkeletonContent label={tr('design.loadingRelatedTasks')} />}
    {read.error && <ErrorLine error={read.error} />}
    {outcome != null && <>
      <p className="text-xs text-muted-foreground">{tr('design.ofTasksDoneStartedNotStarted', { done: outcome.tasks.done, total: outcome.tasks.total, started: outcome.tasks.started, not_started: outcome.tasks.not_started })}</p>
      {outcome.plans.length === 0 && <p className="text-xs text-muted-foreground">{tr('design.noPlanServesThisOutcomeYet')}</p>}
      {outcome.plans.map(({ plan, tasks }) => {
        const target = plan.workflow_id ?? plan.draft
        return <div key={plan.plan_id} className="space-y-1 text-xs">
          {target !== null
            ? <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: target }} dir="auto" className="text-sm font-medium text-accent-line hover:underline">{plan.title}</Link>
            : <span dir="auto" className="text-sm font-medium">{plan.title}</span>}
          {plan.workflow_id === null && <span className="ms-2 text-muted-foreground">{tr('design.draft')}</span>}
          {plan.workflow_id !== null && <ul className="space-y-0.5">{tasks.map(task => <li key={task.number} className="flex flex-wrap gap-x-2">
            <Link to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task"
              params={{ projectId, workflowId: plan.workflow_id!, version: String(plan.version), task: String(task.number) }}
              className="text-accent-line hover:underline">{taskLabel(task.number)} <span dir="auto">{task.title}</span></Link>
            <span className="text-muted-foreground">{taskStatusLabel(task)}</span>
            {task.access != null && <span className="text-muted-foreground">{accessLabel(task.access)}</span>}
          </li>)}</ul>}
        </div>
      })}
      {outcome.plans_more > 0 && <p className="text-xs text-muted-foreground">{tr('design.morePlans', { plans_more: outcome.plans_more })}</p>}
    </>}
  </section>
}
function OutcomeBranch({ projectId, parent, choose, empty }: { projectId: string; parent?: string; choose: (outcome: Outcome) => void; empty?: string }) {
  const branch = useOutcomePages(projectId, parent)
  return <div className="space-y-2">{branch.pending && <SkeletonContent label={tr('design.loadingOutcomes')} />}
    {empty !== undefined && !branch.pending && !branch.error && branch.items.length === 0 && <Nothing>{empty}</Nothing>}
    {branch.items.map(o => <OutcomeRow key={o.id} projectId={projectId} outcome={o} choose={choose} />)}
    {branch.next && <Button size="sm" variant="secondary" disabled={branch.loading} onClick={() => void branch.more()}>{tr('design.loadMore')}</Button>}{branch.error && <ErrorLine error={branch.error} />}
  </div>
}
function OutcomeRow({ projectId, outcome, choose }: { projectId: string; outcome: Outcome; choose: (outcome: Outcome) => void }) {
  const [expanded, setExpanded] = useState(false)
  return <div><div className="flex items-center gap-2 rounded-xl border border-border bg-card px-3 py-2 text-sm">
    <Button size="icon-sm" variant="ghost" aria-label={`${expanded ? tr('design.collapse') : tr('design.expand')} ${outcome.content.title}`} onClick={() => setExpanded(!expanded)}>
      <ChevronRight aria-hidden className={cn('rtl:rotate-180', expanded && 'rotate-90 rtl:rotate-90')} /></Button>
    <Link to="/projects/$projectId/workspace" params={{ projectId }} search={{ view: 'roadmap', outcome: outcome.id }} className="min-w-0 flex-1 font-medium hover:underline" dir="auto">{outcome.content.title}</Link>
    <Button size="icon-sm" variant="ghost" aria-label={tr('design.destination2', { content: outcome.content.title })} title={tr('design.useAsDestination')} onClick={() => choose(outcome)}><CornerDownRight aria-hidden /></Button>
  </div>{expanded && <div className="ms-4 mt-2 border-s border-border ps-2"><OutcomeBranch projectId={projectId} parent={outcome.id} choose={choose} /></div>}</div>
}
