// One job: how much of the project is in each state and of each kind, and narrowing the view to some of it.

import { tr } from '@/i18n'
import { cn } from 'cn'
import type { GalaxyState } from '@/api/galaxy'
import { kindLabel, STATES, type Filter, type Model } from './model'
import { StateDot } from './state-dot'

export function Legend({ model, filter, onFilter }: { model: Model; filter: Filter; onFilter: (next: Filter) => void }) {
  const states = new Map<GalaxyState, number>()
  const kinds = new Map<string, number>()
  for (const node of model.nodes) {
    states.set(node.state, (states.get(node.state) ?? 0) + 1)
    kinds.set(node.kind, (kinds.get(node.kind) ?? 0) + 1)
  }
  const toggle = <T,>(set: ReadonlySet<T>, value: T) => {
    const next = new Set(set)
    if (!next.delete(value)) next.add(value)
    return next
  }
  const chip = (on: boolean) => cn(
    'flex shrink-0 items-center gap-1.5 rounded-full border px-2.5 py-1 text-2xs whitespace-nowrap transition-colors',
    on ? 'border-accent-line/70 bg-accent-line/20 text-foreground' : 'border-border/60 bg-card/70 text-muted-foreground hover:text-foreground',
  )
  return (
    <div className="flex flex-col items-start gap-1.5">
      <div role="group" aria-label={tr('galaxy.filterByState')} className="flex max-w-full gap-1 overflow-x-auto sm:flex-wrap">
        {STATES.filter(s => states.has(s.id)).map(s => (
          <button key={s.id} type="button" aria-pressed={filter.states.has(s.id)} className={chip(filter.states.has(s.id))}
            onClick={() => onFilter({ ...filter, states: toggle(filter.states, s.id) })}>
            <StateDot state={s.id} />{s.label}<span className="text-faint-foreground tabular-nums">{states.get(s.id)}</span>
          </button>
        ))}
      </div>
      <div role="group" aria-label={tr('galaxy.filterByKind')} className="flex max-w-full gap-1 overflow-x-auto sm:flex-wrap">
        {[...kinds].map(([kind, count]) => (
          <button key={kind} type="button" aria-pressed={filter.kinds.has(kind)} className={chip(filter.kinds.has(kind))}
            onClick={() => onFilter({ ...filter, kinds: toggle(filter.kinds, kind) })}>
            {kindLabel(kind)}<span className="text-faint-foreground tabular-nums">{count}</span>
          </button>
        ))}
      </div>
    </div>
  )
}
