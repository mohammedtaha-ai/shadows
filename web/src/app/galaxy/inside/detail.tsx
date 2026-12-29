// One job: the inside of one table, screen or feature, read like a page.
import { tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { KeyRound, Link2 } from 'lucide-react'
import type { ReactNode } from 'react'
import { outcomeQuery } from '@/api/design'
import type { GalaxyNode } from '@/api/galaxy'
import type { ElementView } from '@/api/project-state'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../../error-line'
import { MockupThumb } from '../../mockup-browser'
import { kindLabel, stateLabel, type Model } from '../model'
import { StateDot } from '../state-dot'
import { useDrawn } from './drawn'
import { Press } from './press'

export function Detail({ model, node, elements }: { model: Model; node: GalaxyNode; elements: ElementView[] }) {
  const element = elements.find(view => view.element.id === node.ref.element_id)?.element
  const linked = (kind: string, side: 'from' | 'to') => model.links
    .filter(link => link.kind === kind && link[side] === node.id)
    .flatMap(link => model.byId.get(side === 'from' ? link.to : link.from) ?? [])
  const content = element?.content
  const { projectId } = useDrawn()
  return (
    <div className="h-full overflow-y-auto">
      <div className="mx-auto max-w-3xl space-y-6 p-4">
        <header className="space-y-1.5 rounded-2xl border border-accent-line/40 bg-card p-4">
          <p className="flex items-center gap-2 text-2xs font-semibold tracking-wide text-muted-foreground uppercase">
            <StateDot state={node.state} />{kindLabel(node.kind)} · {stateLabel(node.state)}
          </p>
          <h1 className="text-xl font-semibold text-foreground"><bdi>{node.title}</bdi></h1>
          {content && 'purpose' in content && <p dir="auto" className="text-sm text-muted-foreground">{content.purpose}</p>}
          {content?.kind === 'screen' && content.route && <p dir="ltr" className="text-start font-mono text-xs text-faint-foreground">{content.route}</p>}
        </header>
        {content?.kind === 'table' && (
          <Section title={tr('galaxy.columns')}>
            <div className="overflow-x-auto rounded-xl border border-border bg-card">
              <table dir="ltr" className="w-full text-start text-xs">
                <tbody>
                  {content.columns.map(column => (
                    <tr key={column.name} className="border-b border-border/60 last:border-0">
                      <td className="w-6 py-2 ps-3">{column.primary_key ? <KeyRound aria-label={tr('galaxy.key')} className="size-3.5 text-warning" />
                        : column.references ? <Link2 aria-label={tr('galaxy.reference')} className="size-3.5 text-accent-line" /> : null}</td>
                      <th scope="row" className="py-2 pe-3 text-start font-mono font-medium">{column.name}</th>
                      <td className="py-2 pe-3 font-mono text-faint-foreground">{column.type_name}</td>
                      <td className="py-2 pe-3 text-muted-foreground"><bdi>{column.meaning}</bdi></td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </Section>
        )}
        {content?.kind === 'screen' && (
          <Section title={tr('galaxy.design')}>
            <div className="relative h-[min(30rem,60vw)] overflow-hidden rounded-xl border border-border bg-muted/40">
              <Design elementId={node.ref.element_id!} name={node.title} />
            </div>
            <Link to="/projects/$projectId/state" params={{ projectId }} search={{ view: 'screens', element: node.ref.element_id! }}
              className="inline-block text-sm text-accent-line hover:underline">{tr('galaxy.openTheDesignAndItsPages')}</Link>
          </Section>
        )}
        {node.kind === 'outcome' && <Outcome model={model} node={node} />}
        {node.kind === 'table' && <>
          <Nodes title={tr('galaxy.references')} nodes={linked('references', 'from')} />
          <Nodes title={tr('galaxy.referencedBy')} nodes={linked('references', 'to').filter(n => n.kind === 'table')} />
        </>}
        {node.kind === 'screen' && <>
          <Nodes title={tr('galaxy.reachedFrom')} nodes={linked('leads_to', 'to')} />
          <Nodes title={tr('galaxy.leadsTo')} nodes={linked('leads_to', 'from')} />
        </>}
        <Nodes title={tr('galaxy.builtBy')} nodes={linked('builds', 'to')} />
      </div>
    </div>
  )
}

/** The approved design at the width of its box, or the quiet placeholder. */
function Design({ elementId, name }: { elementId: string; name: string }) {
  const { projectId } = useDrawn()
  const width = Math.min(736, window.innerWidth - 40)
  return <MockupThumb projectId={projectId} screenId={elementId} name={name} width={width} />
}

function Outcome({ model, node }: { model: Model; node: GalaxyNode }) {
  const { projectId } = useDrawn()
  const outcome = useQuery(outcomeQuery(projectId, node.ref.outcome_id!))
  const content = outcome.data?.outcome.content
  const plans = model.links.filter(link => link.kind === 'serves' && link.to === node.id)
    .flatMap(link => model.byId.get(link.from) ?? []).filter(n => n.kind === 'plan')
  const parts = [node.parent, ...model.links.filter(link => link.kind === 'serves' && link.from === node.id).map(link => link.to)]
    .flatMap(id => (id === null ? [] : model.byId.get(id) ?? [])).filter(n => n.kind === 'part')
  return (
    <>
      {outcome.isPending && <SkeletonContent label={tr('galaxy.loadingTheFeature')} />}
      {outcome.error && <ErrorLine error={outcome.error} />}
      {content && (
        <Section title={tr('galaxy.whatItGives')}>
          <p dir="auto" className="text-sm">{content.intended_result}</p>
          {content.acceptance.length > 0 && <ul className="list-disc space-y-0.5 ps-5 text-sm text-muted-foreground">
            {content.acceptance.map(line => <li key={line} dir="auto">{line}</li>)}
          </ul>}
        </Section>
      )}
      <Section title={tr('galaxy.plans')}>
        {plans.length === 0 && <p className="text-sm text-muted-foreground">{tr('galaxy.noPlanBuildsThisYet')}</p>}
        {plans.map(plan => (
          <div key={plan.id} className="rounded-xl border border-border bg-card p-2">
            <Line node={plan} words={plan.progress ? tr('galaxy.ofTasks', { done: plan.progress.done, total: plan.progress.total }) : stateLabel(plan.state)} strong />
            <div className="ms-3 border-s border-border/60 ps-2">
              {(model.children.get(plan.id) ?? []).map(task => <Line key={task.id} node={task} words={stateLabel(task.state)} />)}
            </div>
          </div>
        ))}
      </Section>
      <Nodes title={tr('galaxy.partsItTouches')} nodes={parts} />
    </>
  )
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return <section className="space-y-2"><h2 className="border-b border-border/60 pb-1 text-sm font-semibold">{title}</h2>{children}</section>
}

function Nodes({ title, nodes }: { title: string; nodes: GalaxyNode[] }) {
  if (nodes.length === 0) return null
  return (
    <Section title={title}>
      <div className="grid gap-1.5 sm:grid-cols-2">
        {nodes.map(node => <div key={node.id} className="rounded-lg border border-border bg-card"><Line node={node} words={kindLabel(node.kind)} /></div>)}
      </div>
    </Section>
  )
}

function Line({ node, words, strong }: { node: GalaxyNode; words: string; strong?: boolean }) {
  return (
    <Press node={node} className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-sm hover:bg-accent-line/10">
      <StateDot state={node.state} />
      <bdi className={`min-w-0 flex-1 truncate ${strong ? 'font-medium' : ''}`}>{node.title}</bdi>
      <span className="shrink-0 text-2xs text-faint-foreground">{words}</span>
    </Press>
  )
}
