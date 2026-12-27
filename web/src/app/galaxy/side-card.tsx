// One job: what the selected body is, what it holds and what it links to.

import { tr } from '@/i18n'
import { Link } from '@tanstack/react-router'
import { ArrowUpRight, X } from 'lucide-react'
import type { GalaxyNode } from '@/api/galaxy'
import { CORE_ID, kindLabel, LINK_WORDS, stateLabel, STATES, type Model } from './model'
import { OpenLink } from './open-link'
import { PartFacts } from './part-facts'
import { StateDot } from './state-dot'

export function SideCard({ projectId, model, node, inside, onSelect, onClose, onEdit, onOpen }: {
  projectId: string; model: Model; node: GalaxyNode; onSelect: (id: string) => void; onClose: () => void
  /** What the 2D form is drawn from inside, when that form is shown. */
  inside: string | null
  onEdit: (partId: string) => void
  onOpen?: (id: string) => void
}) {
  const part = node.kind === 'part' ? node.ref.part_id : null
  const links = new Map<string, GalaxyNode[]>()
  for (const link of model.links) {
    const end = link.from === node.id ? [link.to, LINK_WORDS[link.kind]?.[0]] : link.to === node.id ? [link.from, LINK_WORDS[link.kind]?.[1]] : null
    if (!end) continue
    const words = end[1] ?? tr('galaxy.linked')
    links.set(words, [...(links.get(words) ?? []), model.byId.get(end[0]!)!])
  }
  const children = model.children.get(node.id) ?? []
  const counts = STATES.map(s => ({ ...s, count: children.filter(c => c.state === s.id).length })).filter(s => s.count > 0)
  const linked = (
    <>
      {[...links].map(([words, ends]) => <Group key={words} title={words} nodes={ends} onSelect={onSelect} />)}
      {children.length > 0 && (
        <div className="space-y-1.5">
          <p className="flex flex-wrap gap-x-3 gap-y-1 text-xs text-muted-foreground">
            {counts.map(s => <span key={s.id} className="inline-flex items-center gap-1.5"><StateDot state={s.id} />{s.count} {s.label.toLowerCase()}</span>)}
          </p>
          <Group title={tr('galaxy.holds')} nodes={children} onSelect={onSelect} />
        </div>
      )}
    </>
  )
  return (
    <aside aria-label={tr('galaxy.selectedItem')}
      className="surface-panel absolute inset-x-2 bottom-2 z-20 flex max-h-[48%] flex-col rounded-2xl sm:inset-x-auto sm:top-16 sm:right-3 sm:bottom-3 sm:max-h-none sm:w-80">
      <header className="flex items-start gap-3 border-b border-border/60 p-4">
        <div className="min-w-0 flex-1 space-y-1.5">
          <p className="flex items-center gap-2 text-2xs font-semibold tracking-wide text-muted-foreground uppercase">
            <StateDot state={node.state} />
            {kindLabel(node.kind)} · {stateLabel(node.state)}
          </p>
          <h2 className="text-base leading-snug font-semibold text-foreground"><bdi>{node.title}</bdi></h2>
        </div>
        <button type="button" onClick={onClose} aria-label={tr('galaxy.closeDetails')}
          className="rounded-lg p-1.5 text-muted-foreground hover:bg-accent/30 hover:text-foreground">
          <X aria-hidden className="size-4" />
        </button>
      </header>
      <div className="min-h-0 flex-1 space-y-4 overflow-y-auto p-4 text-sm">
        {node.progress && node.progress.total > 0 && (
          <div className="space-y-1.5">
            <p className="flex justify-between text-xs text-muted-foreground">
              <span>{tr('galaxy.done')}</span><span>{tr('galaxy.of', { done: node.progress.done, total: node.progress.total })}</span>
            </p>
            <div role="progressbar" aria-label={tr('galaxy.tasksDone')} aria-valuemin={0} aria-valuemax={node.progress.total} aria-valuenow={node.progress.done}
              className="h-1.5 overflow-hidden rounded-full bg-accent-line/15">
              <div className="h-full rounded-full bg-success" style={{ width: `${(node.progress.done / node.progress.total) * 100}%` }} />
            </div>
          </div>
        )}
        {part && <PartFacts key={part} projectId={projectId} partId={part} onEdit={() => onEdit(part)} />}
        {part ? (
          // A part's drawing already shows what it holds and links to.
          (links.size > 0 || children.length > 0) && <details>
            <summary className="cursor-pointer text-xs font-semibold text-muted-foreground">{tr('galaxy.everythingLinkedToIt')}</summary>
            <div className="mt-2 space-y-3">{linked}</div>
          </details>
        ) : linked}
      </div>
      {inside !== node.id ? (
        <OpenLink projectId={projectId} node={node} onInside={onOpen} className={OPEN}>
          {node.id === CORE_ID ? tr('galaxy.openProjectState') : tr('galaxy.open')}<ArrowUpRight aria-hidden className="size-4" />
        </OpenLink>
      ) : node.kind === 'table' || node.kind === 'screen' ? (
        <Link to="/projects/$projectId/state" params={{ projectId }} className={OPEN}
          search={{ view: node.kind === 'screen' ? 'screens' : 'tables', element: node.ref.element_id! }}>
          {tr('galaxy.openInProjectState')}<ArrowUpRight aria-hidden className="size-4" />
        </Link>
      ) : node.kind === 'outcome' && (
        <Link to="/projects/$projectId/workspace" params={{ projectId }} search={{ view: 'roadmap', outcome: node.ref.outcome_id! }} className={OPEN}>
          {tr('galaxy.editOnTheRoadmap')}<ArrowUpRight aria-hidden className="size-4" />
        </Link>
      )}
    </aside>
  )
}

const SHOWN = 30
const OPEN = 'm-3 mt-0 flex items-center justify-center gap-2 rounded-xl bg-primary px-3 py-2 text-sm font-medium text-primary-foreground hover:bg-primary/90'

function Group({ title, nodes, onSelect }: { title: string; nodes: GalaxyNode[]; onSelect: (id: string) => void }) {
  return (
    <section className="space-y-1">
      <h3 className="text-xs font-semibold text-muted-foreground">{title}</h3>
      <ul>
        {nodes.slice(0, SHOWN).map((end, i) => (
          <li key={`${end.id}:${i}`}>
            <button type="button" onClick={() => onSelect(end.id)}
              className="flex w-full items-center gap-2 rounded-lg px-2 py-1 text-start hover:bg-accent-line/10">
              <StateDot state={end.state} />
              <span className="min-w-0 flex-1 truncate"><bdi>{end.title}</bdi></span>
              <span className="text-2xs text-faint-foreground">{kindLabel(end.kind)}</span>
            </button>
          </li>
        ))}
      </ul>
      {nodes.length > SHOWN && <p className="px-2 text-2xs text-faint-foreground">{tr('galaxy.andMoreSearchFindsThem', { count: nodes.length - SHOWN })}</p>}
    </section>
  )
}
