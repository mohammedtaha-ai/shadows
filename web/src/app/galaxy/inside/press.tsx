// One job: what pressing anything in a drawing does: select it, or go inside it.
import { cn } from 'cn'
import type { ReactNode } from 'react'
import type { GalaxyNode } from '@/api/galaxy'
import { CORE_ID, kindLabel, stateLabel } from '../model'
import { useDrawn } from './drawn'

/** A node as something to press: once selects it, twice (or Enter again) goes inside. */
export function Press({ node, className, children, label }: { node: GalaxyNode; className?: string; children: ReactNode; label?: string }) {
  const drawn = useDrawn()
  const selected = drawn.selected === node.id
  return (
    <button type="button" data-node={node.id} aria-pressed={selected}
      aria-label={label ?? `${node.title}, ${kindLabel(node.kind)}, ${stateLabel(node.state)}`}
      onClick={event => {
        event.stopPropagation()
        if (selected && event.detail === 0 && node.id !== CORE_ID) drawn.open(node.id)
        else drawn.select(node.id)
      }}
      onDoubleClick={event => { event.stopPropagation(); drawn.open(node.id) }}
      onPointerEnter={() => drawn.hover(node.id)} onPointerLeave={() => drawn.hover(null)}
      onFocus={() => drawn.hover(node.id)} onBlur={() => drawn.hover(null)}
      className={cn('nopan nodrag pointer-events-auto cursor-pointer text-start outline-none transition-[opacity,box-shadow] focus-visible:ring-3 focus-visible:ring-ring/60',
        drawn.faded(node) && 'opacity-30',
        selected ? 'ring-2 ring-accent-line' : drawn.lit?.has(node.id) && 'ring-2 ring-accent-line/50',
        className)}>
      {children}
    </button>
  )
}
