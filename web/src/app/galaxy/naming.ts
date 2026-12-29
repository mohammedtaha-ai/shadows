// One job: which nodes may be named, and how large each must appear first.

import type { GalaxyNode } from '@/api/galaxy'
import { CORE_ID, pathTo, type Model } from './model'

/** How large a body must appear, in pixels of radius, before it is worth naming. */
export const SMALLEST: Record<string, number> = { project: 0, part: 0, plan: 4, outcome: 4.5, task: 5 }

/** Which nodes may be named, in the order they win a place. A task is named only near the selection. */
export function namedNodes(model: Model, selected: string | null, hovered: string | null): GalaxyNode[] {
  const near = new Set<string>()
  if (selected) {
    for (const link of model.links) {
      if (link.from === selected) near.add(link.to)
      if (link.to === selected) near.add(link.from)
    }
    for (const child of model.children.get(selected) ?? []) near.add(child.id)
    const node = model.byId.get(selected)
    if (node?.kind === 'task') for (const sibling of model.children.get(pathTo(model, selected).at(-2)!.id) ?? []) near.add(sibling.id)
  }
  const rank = (node: GalaxyNode) => {
    if (node.id === hovered) return 0
    if (node.id === selected) return 1
    if (near.has(node.id)) return 2
    if (node.kind === 'part') return 3
    if (node.id === CORE_ID) return 4
    if (node.state === 'running' || node.state === 'waiting' || node.state === 'gap') return 5
    return node.kind === 'plan' || node.kind === 'outcome' ? 6 : node.kind === 'task' ? null : 7
  }
  return [model.core, ...model.nodes]
    .map(node => ({ node, rank: rank(node) }))
    .filter((r): r is { node: GalaxyNode; rank: number } => r.rank !== null)
    .sort((a, b) => a.rank - b.rank)
    .slice(0, 400)
    .map(r => r.node)
}

