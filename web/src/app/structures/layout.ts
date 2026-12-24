// One job: place a structure's parts as boxes and its layers as rows inside them: a layer sits above
// the layers it may use, so arrows run downwards.
import dagre from '@dagrejs/dagre'
import type { LayerRef, PartKind, StructureContent } from '@/api/structures'

export const LAYER = { width: 156, height: 40, folder: 15, gap: 14, row: 34 } as const
export const PART = { pad: 14, head: 30 } as const
const ACROSS = 3

/** A `part.layer` reference as a person reads it. */
export const layerName = (ref: string) => ref.replace('.', ' · ')
export const layerKey = (part: string, layer: string) => `${part}/${layer}`
export const refKey = (own: string, ref: LayerRef) => layerKey(ref.part_kind ?? own, ref.layer)

export interface Placed { key: string; part: string; id: string; x: number; y: number; width: number; height: number }
export interface PartBox { name: string; x: number; y: number; width: number; height: number; layers: Placed[] }
export interface Arrow { from: string; to: string }

/** Every "may use" between two layers that exist. */
export function arrowsOf(content: StructureContent): Arrow[] {
  const known = new Set(content.parts.flatMap(part => part.layers.map(layer => layerKey(part.name, layer.id))))
  return content.parts.flatMap(part => part.layers.flatMap(layer => layer.may_use
    .map(ref => ({ from: layerKey(part.name, layer.id), to: refKey(part.name, ref) }))
    .filter(arrow => known.has(arrow.to) && arrow.to !== arrow.from)))
}

/** Rows of one part, top first. A layer's depth is the longest chain it may use within its part. */
function rows(part: PartKind): string[][] {
  const depth = new Map<string, number>()
  const byId = new Map(part.layers.map(layer => [layer.id, layer]))
  const depthOf = (id: string, seen: Set<string>): number => {
    const known = depth.get(id)
    if (known !== undefined) return known
    if (seen.has(id)) return 0
    seen.add(id)
    const inside = (byId.get(id)?.may_use ?? []).filter(ref => (ref.part_kind ?? part.name) === part.name && ref.layer !== id && byId.has(ref.layer))
    const found = inside.length === 0 ? 0 : 1 + Math.max(...inside.map(ref => depthOf(ref.layer, seen)))
    seen.delete(id)
    depth.set(id, found)
    return found
  }
  const levels: string[][] = []
  for (const layer of part.layers) (levels[depthOf(layer.id, new Set())] ??= []).push(layer.id)
  return levels.reverse().flatMap(level => {
    const split: string[][] = []
    for (let i = 0; i < (level?.length ?? 0); i += ACROSS) split.push(level.slice(i, i + ACROSS))
    return split
  })
}

export function layoutStructure(content: StructureContent, folders: Record<string, string[]> = {}) {
  const boxes: PartBox[] = content.parts.map(part => {
    const lines = rows(part)
    const tall = (id: string) => LAYER.height + (folders[layerKey(part.name, id)]?.length ? LAYER.folder : 0)
    const across = Math.max(1, ...lines.map(line => line.length))
    const width = PART.pad * 2 + across * LAYER.width + (across - 1) * LAYER.gap
    let y = PART.head
    const layers: Placed[] = []
    for (const line of lines) {
      const used = line.length * LAYER.width + (line.length - 1) * LAYER.gap
      line.forEach((id, index) => layers.push({ key: layerKey(part.name, id), part: part.name, id,
        x: (width - used) / 2 + index * (LAYER.width + LAYER.gap), y, width: LAYER.width, height: tall(id) }))
      y += Math.max(...line.map(tall)) + LAYER.row
    }
    return { name: part.name, x: 0, y: 0, width, height: lines.length === 0 ? PART.head + 24 : y - LAYER.row + PART.pad, layers }
  })
  const graph = new dagre.graphlib.Graph()
  graph.setGraph({ rankdir: 'TB', nodesep: 28, ranksep: 56 })
  graph.setDefaultEdgeLabel(() => ({}))
  for (const box of boxes) graph.setNode(box.name, { width: box.width, height: box.height })
  const arrows = arrowsOf(content)
  const owner = (key: string) => key.slice(0, key.indexOf('/'))
  for (const arrow of arrows) if (owner(arrow.from) !== owner(arrow.to)) graph.setEdge(owner(arrow.from), owner(arrow.to))
  dagre.layout(graph)
  for (const box of boxes) {
    const found = graph.node(box.name)
    box.x = found.x - box.width / 2
    box.y = found.y - box.height / 2
  }
  return { boxes, arrows,
    width: Math.max(1, ...boxes.map(box => box.x + box.width)),
    height: Math.max(1, ...boxes.map(box => box.y + box.height)) }
}
