// One job: what a part (or the whole project) holds, sorted into the groups its drawing shows.
import type { PartContent } from '@/api/design'
import type { GalaxyNode } from '@/api/galaxy'
import type { ElementView, PartState } from '@/api/project-state'
import type { StructureContent } from '@/api/structures'
import { CORE_ID, type Model } from '../model'

export type LayerBand = { id: string; folder: string; unused: string | null; role: string; uses: string[] }
export type Table = { node: GalaxyNode; columns: { name: string; type: string; key: boolean; refs: string | null }[] }
export type Screen = { node: GalaxyNode; elementId: string; route: string | null }
export type PlanWork = { node: GalaxyNode; tasks: GalaxyNode[] }
export type Feature = { node: GalaxyNode; plans: PlanWork[] }
export type Relation = { from: string; to: string }
export type Box = {
  node: GalaxyNode; kind: string | null; about: string
  inside: GalaxyNode[]; counts: { features: number; screens: number; tables: number }
}

export type PartScope = {
  layers: LayerBand[]
  tables: Table[]
  relations: Relation[]
  screens: Screen[]
  ways: Relation[]
  features: Feature[]
  unplanned: GalaxyNode[]
  otherPlans: PlanWork[]
  children: Box[]
  uses: GalaxyNode[]
  usedBy: GalaxyNode[]
}

export type Facts = {
  /** Each part's own content, by part id, as far as it has arrived. */
  contents: ReadonlyMap<string, PartContent>
  parts: PartState[]
  standards: StructureContent['parts']
  elements: ElementView[]
}

const partId = (node: GalaxyNode) => node.ref.part_id ?? ''

/** The parts a node belongs to: the one it orbits, then every one it also serves. */
function partsOf(model: Model, node: GalaxyNode): Set<string> {
  const found = new Set<string>()
  if (node.parent && model.byId.get(node.parent)?.kind === 'part') found.add(node.parent)
  for (const link of model.links) if (link.from === node.id && link.kind === 'serves' && model.byId.get(link.to)?.kind === 'part') found.add(link.to)
  return found
}

const planWork = (model: Model, node: GalaxyNode): PlanWork =>
  ({ node, tasks: (model.children.get(node.id) ?? []).filter(child => child.kind === 'task') })

function box(model: Model, node: GalaxyNode, facts: Facts): Box {
  const content = facts.contents.get(partId(node))
  const inside = (model.children.get(node.id) ?? []).filter(child => child.kind === 'part')
  const all = new Set([node.id, ...inside.map(part => part.id)])
  const held = (kind: string) => model.nodes.filter(n => n.kind === kind && [...partsOf(model, n)].some(p => all.has(p))).length
  return {
    node, inside, kind: content?.kind ?? facts.parts.find(p => p.part_id === partId(node))?.kind ?? null,
    about: content?.responsibility ?? '',
    counts: { features: held('outcome'), screens: held('screen'), tables: held('table') },
  }
}

/** Which part kinds a kind's layers may import. */
function kindsUsedBy(standards: Facts['standards'], kind: string | null | undefined): Set<string> {
  const found = new Set<string>()
  for (const layer of standards.find(part => part.name === kind)?.layers ?? []) {
    for (const ref of layer.may_use) if (ref.part_kind && ref.part_kind !== kind) found.add(ref.part_kind)
  }
  return found
}

/** Layers top first: one sits above every layer it may use. */
export function bandsOf(content: PartContent | undefined, standards: Facts['standards']): LayerBand[] {
  const specs = standards.find(part => part.name === content?.kind)?.layers ?? []
  const own = content?.layers ?? []
  const inside = (id: string) => (specs.find(s => s.id === id)?.may_use ?? [])
    .filter(ref => (ref.part_kind ?? content?.kind) === content?.kind && ref.layer !== id && own.some(l => l.layer === ref.layer))
    .map(ref => ref.layer)
  const depth = (id: string, seen: Set<string>): number => {
    if (seen.has(id)) return 0
    const below = inside(id)
    return below.length === 0 ? 0 : 1 + Math.max(...below.map(next => depth(next, new Set([...seen, id]))))
  }
  return own.map((layer, at) => ({ layer, at, depth: depth(layer.layer, new Set()) }))
    .sort((a, b) => b.depth - a.depth || a.at - b.at)
    .map(({ layer }) => ({
      id: layer.layer, folder: layer.place ?? '', unused: layer.not_used ?? null,
      role: specs.find(s => s.id === layer.layer)?.role ?? '', uses: inside(layer.layer),
    }))
}

export function tableOf(model: Model, view: ElementView): Table | null {
  const { element } = view
  const node = model.byId.get(`table:${element.id}`)
  if (!node || element.content.kind !== 'table') return null
  return {
    node,
    columns: element.content.columns.map(column => ({
      name: column.name, type: column.type_name, key: column.primary_key ?? false,
      refs: column.references ? `table:${column.references.table}` : null,
    })),
  }
}

export function partScope(model: Model, node: GalaxyNode, facts: Facts): PartScope {
  const mine = facts.elements.filter(view => !view.element.deleted && view.element.part_id === partId(node))
  const tables = mine.flatMap(view => tableOf(model, view) ?? [])
  const screens = mine.flatMap(view => {
    const found = model.byId.get(`screen:${view.element.id}`)
    const content = view.element.content
    return found && content.kind === 'screen' ? [{ node: found, elementId: view.element.id, route: content.route ?? null }] : []
  })
  const among = (ids: Set<string>, kind: string) => model.links
    .filter(link => link.kind === kind && link.from !== link.to && ids.has(link.from) && ids.has(link.to))
    .map(({ from, to }) => ({ from, to }))

  const holds = (other: GalaxyNode) => partsOf(model, other).has(node.id)
  const plans = model.nodes.filter(n => n.kind === 'plan')
  const serving = (feature: GalaxyNode) => plans.filter(plan =>
    model.links.some(link => link.kind === 'serves' && link.from === plan.id && link.to === feature.id))
  const outcomes = model.nodes.filter(n => n.kind === 'outcome' && holds(n))
  const features = outcomes.map(feature => ({ node: feature, plans: serving(feature).map(plan => planWork(model, plan)) }))
  const shown = new Set(features.flatMap(f => f.plans.map(p => p.node.id)))

  const children = (model.children.get(node.id) ?? []).filter(n => n.kind === 'part').map(n => box(model, n, facts))
  const kinds = new Map(facts.parts.map(part => [`part:${part.part_id}`, part.kind ?? null]))
  const used = kindsUsedBy(facts.standards, facts.contents.get(partId(node))?.kind)
  const others = model.nodes.filter(n => n.kind === 'part' && n.id !== node.id && !children.some(c => c.node.id === n.id))
  const own = facts.contents.get(partId(node))?.kind
  return {
    layers: bandsOf(facts.contents.get(partId(node)), facts.standards),
    tables, relations: among(new Set(tables.map(t => t.node.id)), 'references'),
    screens, ways: among(new Set(screens.map(s => s.node.id)), 'leads_to'),
    features: features.filter(f => f.plans.length > 0),
    unplanned: features.filter(f => f.plans.length === 0).map(f => f.node),
    otherPlans: plans.filter(plan => holds(plan) && !shown.has(plan.id)).map(plan => planWork(model, plan)),
    children,
    uses: others.filter(other => used.has(kinds.get(other.id) ?? '')),
    usedBy: others.filter(other => own != null && kindsUsedBy(facts.standards, kinds.get(other.id)).has(own)),
  }
}

export type RootScope = { boxes: Box[]; uses: Relation[]; unplaced: GalaxyNode[] }

export function rootScope(model: Model, facts: Facts): RootScope {
  const top = model.children.get(CORE_ID) ?? []
  const boxes = top.filter(n => n.kind === 'part').map(n => box(model, n, facts))
  // A part under another is drawn inside its box, so its arrows leave from there.
  const home = new Map(boxes.flatMap(b => [b.node, ...b.inside].map(n => [n.id, b.node.id] as const)))
  const kinds = facts.parts.flatMap(part => {
    const id = `part:${part.part_id}`
    return home.has(id) ? [{ home: home.get(id)!, kind: part.kind ?? null }] : []
  })
  const uses = new Map<string, Relation>()
  for (const from of kinds) {
    const used = kindsUsedBy(facts.standards, from.kind)
    for (const to of kinds) {
      if (to.home !== from.home && used.has(to.kind ?? '')) uses.set(`${from.home}>${to.home}`, { from: from.home, to: to.home })
    }
  }
  return { boxes, uses: [...uses.values()], unplaced: top.filter(n => n.kind !== 'part') }
}
