// One job: show Core's project state (stage, parts, plans, gaps, one part in full) as Core gave it.
import { taskLabel } from '@/api/task-label'
import { useQuery } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import { projectStateQuery, type ScopeAccess, type TaskLine, type ElementGap, type ElementView, type PartDetail, type PartState, type PlanProgress, type PlanTasks } from '@/api/project-state'
import { ErrorLine } from '@/app/error-line'
import { Panel } from '@/components/ui/panel'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useMessages } from '@/i18n'
import { projectStateMessages } from './messages'
import { StateBadge } from './state-badge'
import { useSettingNames } from '@/app/setting-names'

const link = 'text-accent-line hover:underline'

const ATTEMPT_KEYS = {
  running: 'statusRunning', committed: 'statusCommitted', failed: 'statusFailed',
  stopped: 'statusStopped', interrupted: 'statusInterrupted',
} as const satisfies Record<NonNullable<TaskLine['attempt']>, string>
const ACCESS_KEYS = {
  read: 'accessRead', write: 'accessWrite', read_write: 'accessReadWrite',
} as const satisfies Record<ScopeAccess, string>

/** A task's status word, chosen by its done mark and attempt state, never by English text. */
function statusKey(task: Pick<TaskLine, 'done' | 'attempt'>) {
  return task.done ? 'statusDone' : task.attempt !== null ? ATTEMPT_KEYS[task.attempt] : 'statusNotStarted'
}

function PlanLine({ projectId, plan }: { projectId: string; plan: PlanProgress }) {
  const t = useMessages(projectStateMessages)
  const target = plan.workflow_id ?? plan.draft
  return (
    <li className="text-xs text-muted-foreground">
      {target !== null ? (
        <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: target }}
          dir="auto" className={link}>
          {plan.title}{plan.workflow_id === null ? t('draftSuffix') : ''}
        </Link>
      ) : <span dir="auto">{plan.title}</span>}
      {' '}
      {t('totalsLine', { done: plan.tasks.done, total: plan.tasks.total, started: plan.tasks.started, notStarted: plan.tasks.not_started })}
    </li>
  )
}

function PlanList({ projectId, plans, more }: { projectId: string; plans: PlanProgress[]; more: number }) {
  const t = useMessages(projectStateMessages)
  return (
    <>
      {plans.length > 0 && <ul className="mt-1 space-y-0.5">
        {plans.map(plan => <PlanLine key={plan.plan_id} projectId={projectId} plan={plan} />)}
      </ul>}
      {more > 0 && <p className="mt-1 text-xs text-muted-foreground">{t('plansMore', { n: more })}</p>}
    </>
  )
}

function PartCard({ projectId, part, parts }: { projectId: string; part: PartState; parts: PartState[] }) {
  const t = useMessages(projectStateMessages)
  const parent = part.parent === null ? null : parts.find(other => other.part_id === part.parent)?.title ?? part.parent
  const c = part.elements
  return (
    <article data-state-part={part.part_id} className="rounded-xl border border-border p-3">
      <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
        <Link to="/projects/$projectId/state" params={{ projectId }} search={{ view: 'state', part: part.part_id }}
          dir="auto" className={`text-sm font-medium ${link}`}>
          {part.title}
        </Link>
        <span dir="auto" className="text-xs text-muted-foreground">{part.kind ?? t('noKind')}</span>
        {parent !== null && <span dir="auto" className="text-xs text-muted-foreground">{t('inParent', { parent })}</span>}
      </div>
      <p className="mt-1 text-xs text-muted-foreground">
        {t('elementCounts', { planned: c.planned, built: c.built, gap: c.gap, unchecked: c.unchecked })}
      </p>
      <PlanList projectId={projectId} plans={part.plans} more={part.plans_more} />
    </article>
  )
}

function ElementLink({ projectId, id, kind, name }: { projectId: string; id: string; kind: string; name: string }) {
  const t = useMessages(projectStateMessages)
  if (kind !== 'table' && kind !== 'screen') {
    return (
      <Link to="/projects/$projectId/workspace" params={{ projectId }} search={{ view: 'analysis' }} className={link}>
        {id} · {kind} · <span dir="auto">{name}</span>
      </Link>
    )
  }
  return (
    <Link to="/projects/$projectId/state" params={{ projectId }}
      search={{ view: kind === 'table' ? 'tables' : 'screens', element: id }} className={link}>
      {id} · {kind === 'table' ? t('kindTable') : kind === 'screen' ? t('kindScreen') : kind} · <span dir="auto">{name}</span>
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
  const t = useMessages(projectStateMessages)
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
            <span className="text-muted-foreground">{t(statusKey(task))}</span>
            {task.access != null && <span className="text-muted-foreground">{t(ACCESS_KEYS[task.access])}</span>}
          </li>
        ))}
      </ul>
    </div>
  )
}

function PartDetailSection({ projectId, title, detail, removed }: {
  projectId: string; title: string; detail: PartDetail; removed: boolean
}) {
  const t = useMessages(projectStateMessages)
  const navigate = useNavigate()
  const shown = detail.elements.filter((view: ElementView) => removed || view.state.state !== 'removed')
  const hasRemoved = detail.elements.some(view => view.state.state === 'removed')
  return (
    <section aria-label={t('partDetailLabel')} className="space-y-4">
      <Panel className="space-y-4 p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h2 dir="auto" className="text-base font-semibold">{title}</h2>
          <Link to="/projects/$projectId/state" params={{ projectId }} search={{ view: 'state' }} className={`text-xs ${link}`}>
            {t('allParts')}
          </Link>
        </div>
        {detail.plans.map(plan => <PlanTasksBlock key={plan.plan_id} projectId={projectId} plan={plan} />)}
        {detail.plans_more > 0 && <p className="text-xs text-muted-foreground">{t('plansMore', { n: detail.plans_more })}</p>}
        <div className="space-y-2">
          <h3 className="text-sm font-medium">{t('tablesAndScreens')}</h3>
          {shown.length === 0 && <p className="text-xs text-muted-foreground">{t('noTablesOrScreens')}</p>}
          <ul className="space-y-1 text-xs">
            {shown.map(({ element, state }) => (
              <li key={element.id} className="flex flex-wrap items-center gap-2">
                <StateBadge state={state.state} />
                <ElementLink projectId={projectId} id={element.id} kind={element.content.kind} name={element.content.name} />
                {state.behind && <span className="text-muted-foreground">{t('newerPlanned')}</span>}
              </li>
            ))}
          </ul>
          {hasRemoved && (
            <Button variant="outline" size="sm" onClick={() => void navigate({
              to: '/projects/$projectId/state', params: { projectId },
              search: { view: 'state', part: detail.part_id, removed: removed ? undefined : true },
            })}>
              {removed ? t('hideRemoved') : t('showRemoved')}
            </Button>
          )}
        </div>
      </Panel>
    </section>
  )
}

export function StateView({ projectId, part, removed }: { projectId: string; part?: string; removed: boolean }) {
  const t = useMessages(projectStateMessages)
  const names = useSettingNames()
  const state = useQuery(projectStateQuery(projectId, part))
  if (state.isPending) return <SkeletonContent label={t('stateLoading')} layout="rows" />
  if (state.isError) {
    return part === undefined ? <ErrorLine error={state.error} /> : (
      <section aria-label={t('partLabel')} className="space-y-2">
        <ErrorLine error={state.error} />
        <Link to="/projects/$projectId/state" params={{ projectId }} search={{ view: 'state' }} className={`text-xs ${link}`}>
          {t('allParts')}
        </Link>
      </section>
    )
  }
  const data = state.data
  const partTitle = (id: string) => data.parts.find(other => other.part_id === id)?.title ?? id
  return (
    <div className="space-y-6">
      <Panel className="space-y-1 p-4 text-sm">
        <p>{t('stage', { stage: names.name('stage', data.stage) })}</p>
        <p>{t('mapRevision', { n: data.map_revision })}</p>
        {data.missing.length > 0 && <p dir="auto">{t('missing', { items: names.lacking(data.missing) })}</p>}
      </Panel>
      {data.parts.length === 0 && data.unassigned.length === 0 && (
        <p className="text-sm text-muted-foreground">{t('noParts')}</p>
      )}
      {data.task_totals !== undefined && (
        <section aria-label={t('taskTotalsLabel')} className="space-y-1">
          <h2 className="text-sm font-medium">{t('tasksHeading')}</h2>
          <p className="text-xs text-muted-foreground">
            {t('totalsLine', { done: data.task_totals.done, total: data.task_totals.total, started: data.task_totals.started, notStarted: data.task_totals.not_started })}
          </p>
        </section>
      )}
      {data.outcomes !== undefined && data.outcomes.length > 0 && (
        <section aria-label={t('outcomesLabel')} className="space-y-1">
          <h2 className="text-sm font-medium">{t('outcomesWithPlans')}</h2>
          <ul className="space-y-0.5">
            {data.outcomes.map(outcome => (
              <li key={outcome.outcome_id} className="text-xs text-muted-foreground">
                <Link to="/projects/$projectId/workspace" params={{ projectId }}
                  search={{ view: 'roadmap', outcome: outcome.outcome_id }} dir="auto" className={link}>
                  {outcome.title}
                </Link>
                {' '}{t('outcomeTasksDone', { done: outcome.tasks.done, total: outcome.tasks.total })}
              </li>
            ))}
          </ul>
          {(data.outcomes_more ?? 0) > 0 && <p className="text-xs text-muted-foreground">{t('outcomesMore', { n: data.outcomes_more ?? 0 })}</p>}
        </section>
      )}
      {data.part != null && part !== undefined && (
        <PartDetailSection projectId={projectId} title={partTitle(data.part.part_id)} detail={data.part} removed={removed} />
      )}
      <section aria-label={t('partsLabel')} className="space-y-2">
        {data.parts.map(item => <PartCard key={item.part_id} projectId={projectId} part={item} parts={data.parts} />)}
        {data.parts_more > 0 && <p className="text-xs text-muted-foreground">{t('partsMore', { n: data.parts_more })}</p>}
      </section>
      {data.unassigned.length > 0 && (
        <section aria-label={t('plansNoPartLabel')} className="space-y-1">
          <h2 className="text-sm font-medium">{t('plansNoPartLabel')}</h2>
          <PlanList projectId={projectId} plans={data.unassigned} more={data.unassigned_more} />
        </section>
      )}
      <section aria-label={t('gapsLabel')} className="space-y-2">
        <h2 className="text-sm font-medium">{t('gapsLabel')}</h2>
        {data.gaps.length === 0 && <p className="text-xs text-muted-foreground">{t('noGaps')}</p>}
        <ul className="space-y-2">
          {data.gaps.map(gap => <GapLine key={gap.element_id} projectId={projectId} gap={gap} parts={data.parts} />)}
        </ul>
        {data.gaps_more > 0 && <p className="text-xs text-muted-foreground">{t('gapsMore', { n: data.gaps_more })}</p>}
      </section>
    </div>
  )
}
