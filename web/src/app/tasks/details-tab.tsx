import { getRouteApi, Link } from '@tanstack/react-router'
import type { PlanDelivery, PlanTask } from '@/api/workflows'
import type { ReactNode } from 'react'
import { useMessages } from '@/i18n'
import { tasksMessages } from '../tasks-messages'
import { MockupReferences } from './mockup-references'

type Scope = PlanDelivery['tasks'][number]['ownership']['reads'][number]

function Heading({ name }: { name: string }) {
  return <h3 className="mb-1 text-2xs font-semibold tracking-wider text-faint-foreground uppercase">{name}</h3>
}

/** One access mode's paths; each shows the parts Core says own it, or that none does. */
function Paths({ name, paths, scopes, projectId, titles }: {
  name: string; paths: string[]; scopes: Scope[] | undefined; projectId: string; titles: Map<string, string>
}) {
  const t = useMessages(tasksMessages)
  return (
    <section className="mb-4">
      <Heading name={name} />
      {paths.length === 0 ? <p className="text-xs text-faint-foreground">{t('none')}</p> : (
        <ul className="space-y-1">
          {paths.map((p) => {
            const owners = scopes?.find((s) => s.path === p)?.owners
            return (
              <li key={p} className="text-xs">
                <span dir="ltr" className="font-mono">{p}</span>
                {owners !== undefined && (owners.length === 0
                  ? <span className="ms-2 text-faint-foreground">{t('unmapped')}</span>
                  : owners.map((o) => (
                    <Link key={o.part_id} to="/projects/$projectId/workspace" params={{ projectId }}
                      search={{ view: 'map', part: o.part_id }} dir="auto" className="ms-2 underline">
                      {titles.get(o.part_id) ?? o.part_id}
                    </Link>
                  )))}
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
    <div className="max-w-2xl px-6 py-4 text-sm">
      <section className="mb-4">
        <Link to="/projects/$projectId/new" params={{ projectId }} className="mb-3 inline-block text-primary underline"
          search={{ role: 'ui_ux', workflow_id: workflowId, version: Number(version), task: task.number }}>{t('briefDesignScreens')}</Link>
        <Heading name={t('detailsGoal')} />
        <p dir="auto" className="text-muted-foreground">{task.goal}</p>
      </section>
      {delivery != null && delivery.outcomes.length > 0 && (
        <section className="mb-4" aria-label={t('detailsOutcomesServed')}>
          <Heading name={t('detailsOutcomes')} />
          <ul className="space-y-1">
            {delivery.outcomes.map((o) => (
              <li key={o.outcome_id} className="text-xs">
                <Link to="/projects/$projectId/workspace" params={{ projectId }}
                  search={{ view: 'roadmap', outcome: o.outcome_id }} dir="auto" className="underline">{o.title}</Link>
              </li>
            ))}
          </ul>
        </section>
      )}
      <Paths name={t('detailsWrites')} paths={task.writes} scopes={owned?.writes} projectId={projectId} titles={titles} />
      <Paths name={t('detailsReads')} paths={task.reads} scopes={owned?.reads} projectId={projectId} titles={titles} />
      <MockupReferences projectId={projectId} pins={task.contract?.mockups} />
      {!!task.contract?.steps?.length && (
        <section className="mb-4">
          <Heading name={t('detailsSteps')} />
          <ol className="ms-4 list-decimal space-y-1 text-xs">
            {task.contract.steps.map((step, index) => <li key={index} dir="auto">{step}</li>)}
          </ol>
        </section>
      )}
      <section className="mb-4">
        <Heading name={t('detailsAcceptance')} />
        <ol className="space-y-1">
          {task.acceptance.map((item) => <li key={item.number} dir="auto" className="text-xs">{item.number}. {item.text}</li>)}
        </ol>
      </section>
      {executor}
    </div>
  )
}
