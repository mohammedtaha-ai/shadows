// One job: show Core's project state (stage, parts, plans, gaps, one part in full) as Core gave it.
import { Rich, tr, word } from '@/i18n'
import { taskLabel } from '@/api/task-label'
import { useQuery } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import { accessLabel, projectStateQuery, taskStatusLabel, type ElementGap, type ElementView, type PartDetail, type PartState, type PlanProgress, type PlanTasks } from '@/api/project-state'
import { ErrorLine } from '@/app/error-line'
import { Panel } from '@/components/ui/panel'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { StateBadge } from './state-badge'

const link = 'text-accent-line hover:underline'

function PlanLine({ projectId, plan }: { projectId: string; plan: PlanProgress }) {
  const target = plan.workflow_id ?? plan.draft
  return (
    <li className="text-xs text-muted-foreground">
      {target !== null ? (
        <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: target }}
          dir="auto" className={link}>
          {plan.workflow_id === null ? tr('projectState.planDraft', { plan: plan.title }) : plan.title}
        </Link>
      ) : <span dir="auto">{plan.title}</span>}
      {' '}
      {tr('projectState.tasksProgress', { done: plan.tasks.done, total: plan.tasks.total, started: plan.tasks.started, waiting: plan.tasks.not_started })}
    </li>
  )
}

function PlanList({ projectId, plans, more }: { projectId: string; plans: PlanProgress[]; more: number }) {
  return (
    <>
      {plans.length > 0 && <ul className="mt-1 space-y-0.5">
        {plans.map(plan => <PlanLine key={plan.plan_id} projectId={projectId} plan={plan} />)}
      </ul>}
      {more > 0 && <p className="mt-1 text-xs text-muted-foreground">{tr('projectState.morePlans', { more })}</p>}
    </>
  )
}

function PartCard({ projectId, part, parts }: { projectId: string; part: PartState; parts: PartState[] }) {
  const parent = part.parent === null ? null : parts.find(other => other.part_id === part.parent)?.title ?? part.parent
  const c = part.elements
  return (
    <article data-state-part={part.part_id} className="rounded-xl border border-border p-3">
      <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
        <Link to="/projects/$projectId/state" params={{ projectId }} search={{ view: 'state', part: part.part_id }}
          dir="auto" className={`text-sm font-medium ${link}`}>
          {part.title}
        </Link>
        <span dir="auto" className="text-xs text-muted-foreground">{part.kind ?? tr('projectState.noKind')}</span>
        {parent !== null && <span dir="auto" className="text-xs text-muted-foreground">{tr('projectState.in', { parent })}</span>}
      </div>
      <p className="mt-1 text-xs text-muted-foreground">
        {tr('projectState.plannedBuiltGapUnchecked', { planned: c.planned, built: c.built, gap: c.gap, unchecked: c.unchecked })}
      </p>
      <PlanList projectId={projectId} plans={part.plans} more={part.plans_more} />
    </article>
  )
}

function ElementLink({ projectId, id, kind, name }: { projectId: string; id: string; kind: string; name: string }) {
  if (kind !== 'table' && kind !== 'screen') {
    return (
      <Link to="/projects/$projectId/workspace" params={{ projectId }} search={{ view: 'analysis' }} className={link}>
        {id} · {word(kind)} · <span dir="auto">{name}</span>
      </Link>
    )
  }
  return (
    <Link to="/projects/$projectId/state" params={{ projectId }}
      search={{ view: kind === 'table' ? 'tables' : 'screens', element: id }} className={link}>
      {id} · {word(kind)} · <span dir="auto">{name}</span>
    </Link>
  )
}

function GapLine({ projectId, gap, parts }: { projectId: string; gap: ElementGap; parts: PartState[] }) {
  const part = parts.find(other => other.part_id === gap.part_id)?.title ?? gap.part_id
  return (
    <li className="space-y-0.5 text-xs">
      <div className="flex flex-wrap items-center gap-2">
        <StateBadge state={gap.state} />
        <ElementLink projectId={projectId} id={gap.element_id} kind={gap.kind} name={gap.name} />
        <span dir="auto" className="text-muted-foreground">{part}</span>
      </div>
      <p dir="auto" className="text-muted-foreground">{gap.why}</p>
    </li>
  )
}

function PlanTasksBlock({ projectId, plan }: { projectId: string; plan: PlanTasks }) {
  return (
    <div className="space-y-1">
      <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: plan.workflow_id }}
        dir="auto" className={`text-sm font-medium ${link}`}>
        {plan.title}
      </Link>
      <ul className="space-y-0.5 text-xs">
        {plan.tasks.map(task => (
          <li key={task.number} className="flex flex-wrap gap-x-2">
            <Link to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task"
              params={{ projectId, workflowId: plan.workflow_id, version: String(plan.version), task: String(task.number) }}
              className={link}>
              {taskLabel(task.number)} <span dir="auto">{task.title}</span>
            </Link>
            <span className="text-muted-foreground">{taskStatusLabel(task)}</span>
            {task.access != null && <span className="text-muted-foreground">{accessLabel(task.access)}</span>}
          </li>
        ))}
      </ul>
    </div>
  )
}

function PartDetailSection({ projectId, title, detail, removed }: {
  projectId: string; title: string; detail: PartDetail; removed: boolean
}) {
  const navigate = useNavigate()
  const shown = detail.elements.filter((view: ElementView) => removed || view.state.state !== 'removed')
  const hasRemoved = detail.elements.some(view => view.state.state === 'removed')
  return (
    <section aria-label={tr('projectState.partDetail')} className="space-y-4">
      <Panel className="space-y-4 p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h2 dir="auto" className="text-base font-semibold">{title}</h2>
          <Link to="/projects/$projectId/state" params={{ projectId }} search={{ view: 'state' }} className={`text-xs ${link}`}>
            {tr('projectState.allParts')}
          </Link>
        </div>
        {detail.plans.map(plan => <PlanTasksBlock key={plan.plan_id} projectId={projectId} plan={plan} />)}
        {detail.plans_more > 0 && <p className="text-xs text-muted-foreground">{tr('projectState.morePlans2', { plans_more: detail.plans_more })}</p>}
        <div className="space-y-2">
          <h3 className="text-sm font-medium">{tr('projectState.tablesAndScreens')}</h3>
          {shown.length === 0 && <p className="text-xs text-muted-foreground">{tr('projectState.noTablesOrScreensInThisPart')}</p>}
          <ul className="space-y-1 text-xs">
            {shown.map(({ element, state }) => (
              <li key={element.id} className="flex flex-wrap items-center gap-2">
                <StateBadge state={state.state} />
                <ElementLink projectId={projectId} id={element.id} kind={element.content.kind} name={element.content.name} />
                {state.behind && <span className="text-muted-foreground">{tr('projectState.newerRevisionPlanned')}</span>}
              </li>
            ))}
          </ul>
          {hasRemoved && (
            <Button variant="outline" size="sm" onClick={() => void navigate({
              to: '/projects/$projectId/state', params: { projectId },
              search: { view: 'state', part: detail.part_id, removed: removed ? undefined : true },
            })}>
              {removed ? tr('projectState.hideRemoved') : tr('projectState.showRemoved')}
            </Button>
          )}
        </div>
      </Panel>
    </section>
  )
}

export function StateView({ projectId, part, removed }: { projectId: string; part?: string; removed: boolean }) {
  const state = useQuery(projectStateQuery(projectId, part))
  if (state.isPending) return <SkeletonContent label={tr('projectState.loadingTheProjectsState')} layout="rows" />
  if (state.isError) {
    return part === undefined ? <ErrorLine error={state.error} /> : (
      <section aria-label={tr('projectState.part')} className="space-y-2">
        <ErrorLine error={state.error} />
        <Link to="/projects/$projectId/state" params={{ projectId }} search={{ view: 'state' }} className={`text-xs ${link}`}>
          {tr('projectState.allParts')}
        </Link>
      </section>
    )
  }
  const data = state.data
  const partTitle = (id: string) => data.parts.find(other => other.part_id === id)?.title ?? id
  return (
    <div className="space-y-6">
      <Panel className="space-y-1 p-4 text-sm">
        <p>{tr('projectState.stage', { stage: word(data.stage) })}</p>
        <p>{tr('projectState.mapRevision', { map_revision: data.map_revision })}</p>
        {data.missing.length > 0 && <p dir="auto">{tr('projectState.missing', { missing: data.missing.join(', ') })}</p>}
      </Panel>
      {data.parts.length === 0 && data.unassigned.length === 0 && (
        <p className="text-sm text-muted-foreground">{tr('projectState.noPartsYetTheMapComesFrom')}</p>
      )}
      {data.task_totals !== undefined && (
        <section aria-label={tr('projectState.taskTotals')} className="space-y-1">
          <h2 className="text-sm font-medium">{tr('projectState.tasks')}</h2>
          <p className="text-xs text-muted-foreground">
            {tr('projectState.ofDoneStartedNotStarted', { done: data.task_totals.done, total: data.task_totals.total, started: data.task_totals.started, not_started: data.task_totals.not_started })}
          </p>
        </section>
      )}
      {data.outcomes !== undefined && data.outcomes.length > 0 && (
        <section aria-label={tr('projectState.outcomes2')} className="space-y-1">
          <h2 className="text-sm font-medium">{tr('projectState.outcomesWithPlans')}</h2>
          <ul className="space-y-0.5">
            {data.outcomes.map(outcome => (
              <li key={outcome.outcome_id} className="text-xs text-muted-foreground">
                <Rich text="projectState.ofTasksDone" values={{ outcome: outcome.title, done: outcome.tasks.done, total: outcome.tasks.total }} parts={{ link: <Link to="/projects/$projectId/workspace" params={{ projectId }}
                  search={{ view: 'roadmap', outcome: outcome.outcome_id }} dir="auto" className={link} /> }} />
              </li>
            ))}
          </ul>
          {(data.outcomes_more ?? 0) > 0 && <p className="text-xs text-muted-foreground">{tr('projectState.moreOutcomes', { count: data.outcomes_more ?? 0 })}</p>}
        </section>
      )}
      {data.part != null && part !== undefined && (
        <PartDetailSection projectId={projectId} title={partTitle(data.part.part_id)} detail={data.part} removed={removed} />
      )}
      <section aria-label={tr('projectState.parts')} className="space-y-2">
        {data.parts.map(item => <PartCard key={item.part_id} projectId={projectId} part={item} parts={data.parts} />)}
        {data.parts_more > 0 && <p className="text-xs text-muted-foreground">{tr('projectState.moreParts', { parts_more: data.parts_more })}</p>}
      </section>
      {data.unassigned.length > 0 && (
        <section aria-label={tr('projectState.plansWithNoPart')} className="space-y-1">
          <h2 className="text-sm font-medium">{tr('projectState.plansWithNoPart')}</h2>
          <PlanList projectId={projectId} plans={data.unassigned} more={data.unassigned_more} />
        </section>
      )}
      <section aria-label={tr('projectState.gaps')} className="space-y-2">
        <h2 className="text-sm font-medium">{tr('projectState.gaps')}</h2>
        {data.gaps.length === 0 && <p className="text-xs text-muted-foreground">{tr('projectState.noGaps')}</p>}
        <ul className="space-y-2">
          {data.gaps.map(gap => <GapLine key={gap.element_id} projectId={projectId} gap={gap} parts={data.parts} />)}
        </ul>
        {data.gaps_more > 0 && <p className="text-xs text-muted-foreground">{tr('projectState.moreGaps', { gaps_more: data.gaps_more })}</p>}
      </section>
    </div>
  )
}
