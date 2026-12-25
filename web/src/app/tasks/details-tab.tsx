import { getRouteApi, Link } from '@tanstack/react-router'
import type { PlanDelivery, PlanTask } from '@/api/workflows'
import { Fragment, type ReactNode } from 'react'
import { useMessages } from '@/i18n'
import { tasksMessages } from '../tasks-messages'
import { MockupReferences } from './mockup-references'

type Scope = PlanDelivery['tasks'][number]['ownership']['reads'][number]

function Heading({ name }: { name: string }) {
  return <h3 className="text-sm font-semibold">{name}</h3>
}

const card = 'space-y-2 rounded-xl border border-border bg-card p-4'

/** One access mode's paths; each shows the parts Core says own it, or that none does. */
function Paths({ name, paths, scopes, projectId, titles }: {
  name: string; paths: string[]; scopes: Scope[] | undefined; projectId: string; titles: Map<string, string>
}) {
  const t = useMessages(tasksMessages)
  return (
    <section className="space-y-1.5">
      <h4 className="text-xs font-medium text-muted-foreground">{name}</h4>
      {paths.length === 0 ? <p className="text-xs text-faint-foreground">{t('none')}</p> : (
        <ul className="space-y-1">
          {paths.map((p) => {
            const owners = scopes?.find((s) => s.path === p)?.owners
            return (
              // The gap is the row's: a margin on a part's own link would follow the direction of its name.
              <li key={p} className="flex flex-wrap items-baseline gap-x-2 text-xs">
                <span dir="ltr" className="font-mono break-all">{p}</span>
                {owners !== undefined && (owners.length === 0
                  ? <> <span className="text-faint-foreground">{t('unmapped')}</span></>
                  : owners.map((o) => <Fragment key={o.part_id}>
                    {' '}<Link to="/projects/$projectId/workspace" params={{ projectId }}
                      search={{ view: 'map', part: o.part_id }} dir="auto" className="underline">
                      {titles.get(o.part_id) ?? o.part_id}
                    </Link>
                  </Fragment>))}
              </li>
            )
          })}
        </ul>
      )}
    </section>
  )
}

export function DetailsTab({ task, executor, delivery, projectId }: {
  task: PlanTask
  executor: ReactNode
  delivery?: PlanDelivery | null
  projectId: string
}) {
  const t = useMessages(tasksMessages)
  const { workflowId, version } = getRouteApi('/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task').useParams()
  const owned = delivery?.tasks.find((t) => t.number === task.number)?.ownership
  const titles = new Map([...(delivery?.parts ?? []), ...(delivery?.task_parts ?? [])].map((p) => [p.part_id, p.title]))
  return (
    <div className="mx-auto grid w-full max-w-5xl items-start gap-4 px-4 py-5 text-sm sm:px-8 lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
      <div className="min-w-0 space-y-4">
        <section className={card}>
          <div className="flex items-center justify-between gap-3">
            <Heading name={t('detailsGoal')} />
            <Link to="/projects/$projectId/new" params={{ projectId }} className="shrink-0 text-xs text-accent-line hover:underline"
              search={{ role: 'ui_ux', workflow_id: workflowId, version: Number(version), task: task.number }}>{t('briefDesignScreens')}</Link>
          </div>
          <p dir="auto" className="text-muted-foreground">{task.goal}</p>
        </section>
        <section className={card}>
          <Heading name={t('detailsAcceptance')} />
          <ol className="space-y-1.5">
            {task.acceptance.map((item) => <li key={item.number} dir="auto" className="flex gap-2">
              <span className="w-4 shrink-0 font-mono text-2xs text-faint-foreground">{item.number}.</span> <span>{item.text}</span>
            </li>)}
          </ol>
        </section>
        {!!task.contract?.steps?.length && (
          <section className={card}>
            <Heading name={t('detailsSteps')} />
            <ol className="ms-4 list-decimal space-y-1 marker:text-muted-foreground">
              {task.contract.steps.map((step, index) => <li key={index} dir="auto">{step}</li>)}
            </ol>
          </section>
        )}
        <MockupReferences projectId={projectId} pins={task.contract?.mockups} />
      </div>
      <div className="min-w-0 space-y-4">
        {delivery != null && delivery.outcomes.length > 0 && (
          <section className={card} aria-label={t('detailsOutcomesServed')}>
            <Heading name={t('detailsOutcomes')} />
            <ul className="space-y-1">
              {delivery.outcomes.map((o) => (
                <li key={o.outcome_id} className="text-xs">
                  <Link to="/projects/$projectId/workspace" params={{ projectId }}
                    search={{ view: 'roadmap', outcome: o.outcome_id }} dir="auto" className="hover:underline">{o.title}</Link>
                </li>
              ))}
            </ul>
          </section>
        )}
        <section className={card}>
          <Heading name={t('filesHeading')} />
          <Paths name={t('detailsWrites')} paths={task.writes} scopes={owned?.writes} projectId={projectId} titles={titles} />
          <Paths name={t('detailsReads')} paths={task.reads} scopes={owned?.reads} projectId={projectId} titles={titles} />
        </section>
        <div className="rounded-xl border border-border bg-card p-4 empty:hidden">{executor}</div>
      </div>
    </div>
  )
}
