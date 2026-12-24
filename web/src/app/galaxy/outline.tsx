// One job: the same project as a nested list, for a keyboard, a screen reader, or a browser without WebGL.

import { ChevronRight } from 'lucide-react'
import { useState } from 'react'
import type { GalaxyNode } from '@/api/galaxy'
import { CORE_ID, matches, pathTo, type Filter, type Model } from './model'
import { StateDot } from './state-dot'
import { useMessages } from '@/i18n'
import { galaxyMessages } from './messages'
import { useGalaxyWords } from './words'

type Props = { model: Model; filter: Filter; selected: string | null; onSelect: (id: string) => void }

export function Outline({ model, filter, selected, onSelect }: Props) {
  const t = useMessages(galaxyMessages)
  // A node is listed when it passes the filter or leads to one that does.
  const kept = new Set<string>()
  const narrowed = filter.kinds.size > 0 || filter.states.size > 0
  if (narrowed) {
    for (const node of model.nodes) {
      if (matches(filter, node)) for (const step of pathTo(model, node.id)) kept.add(step.id)
    }
  }
  const open = new Set(selected ? pathTo(model, selected).map(n => n.id) : [])
  const shown = (node: GalaxyNode) => !narrowed || kept.has(node.id)
  return (
    <nav aria-label={t('outline')} className="mt-14 min-h-0 flex-1 overflow-y-auto px-3 pb-3 max-sm:mt-24">
      <ul className="mx-auto max-w-3xl space-y-0.5">
        {(model.children.get(CORE_ID) ?? []).filter(shown).map(node => (
          <Item key={node.id} node={node} model={model} filter={filter} selected={selected} onSelect={onSelect} shown={shown} open={open} />
        ))}
      </ul>
    </nav>
  )
}

function Item({ node, shown, open, ...props }: Props & { node: GalaxyNode; shown: (n: GalaxyNode) => boolean; open: ReadonlySet<string> }) {
  const words = useGalaxyWords()
  const t = useMessages(galaxyMessages)
  const children = (props.model.children.get(node.id) ?? []).filter(shown)
  const [toggled, setToggled] = useState<boolean | null>(null)
  // A plan's tasks are many, so they wait to be asked for.
  const expanded = toggled ?? (node.kind === 'part' || node.kind === 'outcome' || open.has(node.id))
  return (
    <li>
      <div className={`flex items-center gap-1 rounded-lg ${props.selected === node.id ? 'bg-accent-line/15' : ''}`}>
        {children.length > 0 ? (
          <button type="button" aria-expanded={expanded} aria-label={t(expanded ? 'fold' : 'unfold', { title: node.title })}
            onClick={() => setToggled(!expanded)} className="rounded-md p-1 text-faint-foreground hover:text-foreground">
            <ChevronRight aria-hidden className={`size-3.5 ${expanded ? 'rotate-90' : 'rtl:-scale-x-100'}`} />
          </button>
        ) : <span className="w-5.5 shrink-0" />}
        <button type="button" onClick={() => props.onSelect(node.id)}
          className="flex min-w-0 flex-1 items-center gap-2 rounded-lg px-1.5 py-1.5 text-start text-sm hover:bg-accent-line/10">
          <StateDot state={node.state} />
          <span className="min-w-0 flex-1 truncate"><bdi>{node.title}</bdi></span>
          {node.progress && <span className="text-2xs text-faint-foreground tabular-nums">{node.progress.done}/{node.progress.total}</span>}
          <span className="shrink-0 text-2xs text-muted-foreground">{words.kind(node.kind)} · {words.state(node.state)}</span>
        </button>
      </div>
      {expanded && children.length > 0 && (
        <ul className="ms-3 space-y-0.5 border-s border-border/50 ps-2">
          {children.map(child => <Item key={child.id} node={child} shown={shown} open={open} {...props} />)}
        </ul>
      )}
    </li>
  )
}
