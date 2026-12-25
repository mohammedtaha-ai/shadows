// One job: show Core's project state (stage, plans, parts, gaps, one part in full) as Core gave it.
import { taskLabel } from '@/api/task-label'
import { useQuery } from '@tanstack/react-query'
import { Fragment, type ReactNode } from 'react'
import { Link, useNavigate } from '@tanstack/react-router'
import { projectStateQuery, type ScopeAccess, type ElementGap, type ElementView, type PartDetail, type PartState, type PlanProgress, type PlanTasks, type ProjectStateView, type TaskCounts } from '@/api/project-state'
import { ReadLine } from '@/app/read-line'
import { taskState } from '@/app/task-state'
import { TaskStateMark } from '@/app/task-state-mark'
import { Panel } from '@/components/ui/panel'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { Ltr, useMessages } from '@/i18n'
import { projectStateMessages } from './messages'
import { StateBadge } from './state-badge'
import { useSettingNames } from '@/app/setting-names'

const link = 'text-accent-line hover:underline'

const ACCESS_KEYS = {
  read: 'accessRead', write: 'accessWrite', read_write: 'accessReadWrite',
} as const satisfies Record<ScopeAccess, string>

function Totals({ tasks }: { tasks: TaskCounts }) {
  const t = useMessages(projectStateMessages)
  return t('totalsLine', { done: tasks.done, total: tasks.total, started: tasks.started, notStarted: tasks.not_started })
}

/** A plan with how far it came; a draft has no approved tasks to count, and says that it is one. */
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
      {plan.workflow_id !== null && <>{' '}<Totals tasks={plan.tasks} /></>}
    </li>
  )
}

function PlanList({ projectId, plans, children }: { projectId: string; plans: readonly PlanProgress[]; children?: ReactNode }) {
  return (
    <>
      {plans.length > 0 && <ul className="mt-1 space-y-0.5">
        {plans.map(plan => <PlanLine key={plan.plan_id} projectId={projectId} plan={plan} />)}
      </ul>}
      {children}
    </>
  )
}

/** Plans that a list leaves out, and the page that has every plan with its progress. */
function MorePlans({ projectId, more }: { projectId: string; more: number }) {
  const t = useMessages(projectStateMessages)
  if (more <= 0) return null
  return (
    <p className="mt-1 text-xs">
      <Link to="/projects/$projectId/tasks" params={{ projectId }} className={link}>{t('plansMore', { n: more })}</Link>
    </p>
  )
}

/** The roadmap's outcomes, each with its own tasks and the plans that serve it by name; how far a plan came stands
 * with its part. */
function Outcomes({ projectId, data }: { projectId: string; data: ProjectStateView }) {
  const t = useMessages(projectStateMessages)
  const plans = new Map([...data.parts.flatMap(part => part.plans), ...data.unassigned].map(plan => [plan.plan_id, plan]))
  const outcomes = data.outcomes ?? []
  if (outcomes.length === 0) return null
  return (
    <section aria-label={t('outcomesLabel')} className="space-y-1">
      <h2 className="text-sm font-medium">{t('outcomesWithPlans')}</h2>
      <ul className="space-y-2">
        {outcomes.map(outcome => {
          const known = outcome.plans.flatMap(id => plans.get(id) ?? [])
          return (
            <li key={outcome.outcome_id} className="text-xs text-muted-foreground">
              <Link to="/projects/$projectId/workspace" params={{ projectId }}
                search={{ view: 'roadmap', outcome: outcome.outcome_id }} dir="auto" className={`text-sm ${link}`}>
                {outcome.title}
              </Link>
              {' '}{t('outcomeTasksDone', { done: outcome.tasks.done, total: outcome.tasks.total })}
              {known.length > 0 && <p>{t('servedBy')}{' '}{known.map((plan, at) => {
                const target = plan.workflow_id ?? plan.draft
                return <Fragment key={plan.plan_id}>{at > 0 && t('listComma')}{target === null ? <bdi>{plan.title}</bdi>
                  : <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: target }} className={link}><bdi>{plan.title}</bdi></Link>}</Fragment>
              })}</p>}
              <MorePlans projectId={projectId} more={outcome.plans.length - known.length} />
            </li>
          )
        })}
      </ul>
      {(data.outcomes_more ?? 0) > 0 && <p className="text-xs text-muted-foreground">{t('outcomesMore', { n: data.outcomes_more ?? 0 })}</p>}
    </section>
  )
}

function ProjectTotals({ data }: { data: ProjectStateView }) {
  const t = useMessages(projectStateMessages)
  const plans = new Set([...data.parts.flatMap(part => part.plans), ...data.unassigned].map(plan => plan.plan_id))
  // Of one plan the total says nothing that its own line does not.
  if (data.task_totals === undefined || (plans.size < 2 && data.unassigned_more === 0)) return null
  return (
    <section aria-label={t('taskTotalsLabel')} className="space-y-1">
      <h2 className="text-sm font-medium">{t('tasksHeading')}</h2>
      <p className="text-xs text-muted-foreground"><Totals tasks={data.task_totals} /></p>
    </section>
  )
}

const nothingRecorded = (elements: PartState['elements']) => Object.values(elements).every(n => n === 0)

function PartCard({ projectId, part, parts }: { projectId: string; part: PartState; parts: PartState[] }) {
  const t = useMessages(projectStateMessages)
  const parent = part.parent === null ? null : parts.find(other => other.part_id === part.parent)?.title ?? part.parent
  const c = part.elements
  return (
    <article data-state-part={part.part_id} className="rounded-xl border border-border p-3">
      <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
        <Link to="/projects/$projectId/state" params={{ projectId }} search={{ view: 'state', part: part.part_id }}
          dir="auto" className={`text-sm font-medium ${link}`}>
          {part.title.trim() || part.kind || part.part_id}
        </Link>
        {parent !== null && <span dir="auto" className="text-xs text-muted-foreground">{t('inParent', { parent })}</span>}
        {/* What kind a part is, the map tells; that it still has none is something to do. */}
        {!part.kind && <span className="text-xs text-muted-foreground">{t('noKind')}</span>}
      </div>
      <p className="mt-1 text-xs text-muted-foreground">
        {nothingRecorded(c) ? t('nothingRecorded') : t('elementCounts', { planned: c.planned, built: c.built, gap: c.gap, unchecked: c.unchecked })}
      </p>
      <PlanList projectId={projectId} plans={part.plans}>
        {part.plans_more > 0 && <p className="mt-1 text-xs">
          <Link to="/projects/$projectId/state" params={{ projectId }} search={{ view: 'state', part: part.part_id }} className={link}>
            {t('plansMore', { n: part.plans_more })}
          </Link>
        </p>}
      </PlanList>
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
      <p className="text-xs text-muted-foreground"><Totals tasks={plan.counts} /></p>
      <ul className="space-y-0.5 text-xs">
        {plan.tasks.map(task => (
          <li key={task.number} className="flex flex-wrap gap-x-2">
            <Link to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task"
              params={{ projectId, workflowId: plan.workflow_id, version: String(plan.version), task: String(task.number) }}
              className={link}>
              <Ltr>{taskLabel(task.number)}</Ltr> <bdi>{task.title}</bdi>
            </Link>
            <TaskStateMark state={taskState(task)} />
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
        <MorePlans projectId={projectId} more={detail.plans_more} />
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

/** Where the project stands on its way, in one line; what cannot be read is said by the state itself. */
export function StageLine({ projectId, part }: { projectId: string; part?: string }) {
  const t = useMessages(projectStateMessages)
  const names = useSettingNames()
  const { data } = useQuery(projectStateQuery(projectId, part))
  const said = data === undefined ? [] : [
    t('stage', { stage: names.name('stage', data.stage) }), t('mapRevision', { n: data.map_revision }),
    ...(data.missing.length > 0 ? [t('missing', { items: names.lacking(data.missing) })] : []),
  ]
  return <p dir="auto" className="min-h-5 text-sm text-muted-foreground">{said.join(' · ')}</p>
}

export function StateView({ projectId, part, removed }: { projectId: string; part?: string; removed: boolean }) {
  const t = useMessages(projectStateMessages)
  const state = useQuery(projectStateQuery(projectId, part))
  if (state.isPending) return <SkeletonContent label={t('stateLoading')} layout="rows" />
  if (state.data === undefined) {
    return part === undefined ? <ReadLine read={state} /> : (
      <section aria-label={t('partLabel')} className="space-y-2">
        <ReadLine read={state} />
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
      <ReadLine read={state} />
      {data.parts.length === 0 && data.unassigned.length === 0 && (
        <p className="text-sm text-muted-foreground">{t('noParts')}</p>
      )}
      <ProjectTotals data={data} />
      <Outcomes projectId={projectId} data={data} />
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
          <PlanList projectId={projectId} plans={data.unassigned}>
            <MorePlans projectId={projectId} more={data.unassigned_more} />
          </PlanList>
        </section>
      )}
      {/* Where nothing is recorded, nothing was compared: no gap is then no news. */}
      {(data.gaps.length > 0 || data.parts.some(item => !nothingRecorded(item.elements))) && (
        <section id="gaps" aria-label={t('gapsLabel')} className="scroll-mt-4 space-y-2">
          <h2 className="text-sm font-medium">{t('gapsLabel')}</h2>
          {data.gaps.length === 0 && <p className="text-xs text-muted-foreground">{t('noGaps')}</p>}
          <ul className="space-y-2">
            {data.gaps.map(gap => <GapLine key={gap.element_id} projectId={projectId} gap={gap} parts={data.parts} />)}
          </ul>
          {data.gaps_more > 0 && <p className="text-xs text-muted-foreground">{t('gapsMore', { n: data.gaps_more })}</p>}
        </section>
      )}
    </div>
  )
}
