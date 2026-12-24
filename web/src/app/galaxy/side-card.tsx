// One job: what the selected body is, what it holds and what it links to.

import { ArrowUpRight, X } from 'lucide-react'
import type { GalaxyNode } from '@/api/galaxy'
import { CORE_ID, STATES, type Model } from './model'
import { OpenLink } from './open-link'
import { StateDot } from './state-dot'
import { useMessages } from '@/i18n'
import { galaxyMessages } from './messages'
import { useGalaxyWords } from './words'

export function SideCard({ projectId, model, node, onSelect, onClose }: {
  projectId: string; model: Model; node: GalaxyNode; onSelect: (id: string) => void; onClose: () => void
}) {
  const words = useGalaxyWords()
  const t = useMessages(galaxyMessages)
  const links = new Map<string, GalaxyNode[]>()
  for (const link of model.links) {
    const far = link.from === node.id ? link.to : link.to === node.id ? link.from : null
    if (far === null) continue
    const title = words.link(link.kind, link.from === node.id ? 'from' : 'to')
    links.set(title, [...(links.get(title) ?? []), model.byId.get(far)!])
  }
  const children = model.children.get(node.id) ?? []
  const counts = STATES.map(state => ({ state, count: children.filter(c => c.state === state).length })).filter(s => s.count > 0)
  return (
    <aside aria-label={t('selected')}
      className="surface-panel absolute inset-x-2 bottom-2 z-20 flex max-h-[48%] flex-col rounded-2xl backdrop-blur-md sm:inset-x-auto sm:top-16 sm:end-3 sm:bottom-3 sm:max-h-none sm:w-80">
      <header className="flex items-start gap-3 border-b border-border/60 p-4">
        <div className="min-w-0 flex-1 space-y-1.5">
          <p className="flex items-center gap-2 text-2xs font-semibold tracking-wide text-muted-foreground uppercase">
            <StateDot state={node.state} />
            {words.kind(node.kind)} · {words.state(node.state)}
          </p>
          <h2 className="text-base leading-snug font-semibold text-foreground"><bdi>{node.title}</bdi></h2>
        </div>
        <button type="button" onClick={onClose} aria-label={t('closeDetails')}
          className="rounded-lg p-1.5 text-muted-foreground hover:bg-accent/30 hover:text-foreground">
          <X aria-hidden className="size-4" />
        </button>
      </header>
      <div className="min-h-0 flex-1 space-y-4 overflow-y-auto p-4 text-sm">
        {node.progress && node.progress.total > 0 && (
          <div className="space-y-1.5">
            <p className="flex justify-between text-xs text-muted-foreground">
              <span>{t('done')}</span><span>{t('doneOf', { done: node.progress.done, total: node.progress.total })}</span>
            </p>
            <div role="progressbar" aria-label={t('tasksDone')} aria-valuemin={0} aria-valuemax={node.progress.total} aria-valuenow={node.progress.done}
              className="h-1.5 overflow-hidden rounded-full bg-accent-line/15">
              <div className="h-full rounded-full bg-success" style={{ width: `${(node.progress.done / node.progress.total) * 100}%` }} />
            </div>
          </div>
        )}
        {[...links].map(([title, ends]) => (
          <Group key={title} title={title} nodes={ends} onSelect={onSelect} />
        ))}
        {children.length > 0 && (
          <div className="space-y-1.5">
            <p className="flex flex-wrap gap-x-3 gap-y-1 text-xs text-muted-foreground">
              {counts.map(({ state, count }) => <span key={state} className="inline-flex items-center gap-1.5"><StateDot state={state} />{count} {words.state(state).toLowerCase()}</span>)}
            </p>
            <Group title={t('holds')} nodes={children} onSelect={onSelect} />
          </div>
        )}
      </div>
      <OpenLink projectId={projectId} node={node}
        className="m-3 mt-0 flex items-center justify-center gap-2 rounded-xl bg-primary px-3 py-2 text-sm font-medium text-primary-foreground hover:bg-primary/90">
        {node.id === CORE_ID ? t('openState') : t('openPage')}<ArrowUpRight aria-hidden className="size-4 rtl:-scale-x-100" />
      </OpenLink>
    </aside>
  )
}

const SHOWN = 30

function Group({ title, nodes, onSelect }: { title: string; nodes: GalaxyNode[]; onSelect: (id: string) => void }) {
  const words = useGalaxyWords()
  const t = useMessages(galaxyMessages)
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
              <span className="text-2xs text-faint-foreground">{words.kind(end.kind)}</span>
            </button>
          </li>
        ))}
      </ul>
      {nodes.length > SHOWN && <p className="px-2 text-2xs text-faint-foreground">{t('andMore', { n: nodes.length - SHOWN })}</p>}
    </section>
  )
}
