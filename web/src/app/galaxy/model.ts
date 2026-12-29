// One job: the graph's lookups — who holds whom, what links to what, and how each
// state and kind reads to a person.

import { tr } from '@/i18n'
import type { Galaxy, GalaxyLink, GalaxyLinkKind, GalaxyNode, GalaxyState } from '@/api/galaxy'

/** The project itself, at the centre; the daemon sends no node for it. */
export const CORE_ID = 'project'

export const STATES: { id: GalaxyState; label: string }[] = [
  { id: 'running', label: tr('galaxy.running') },
  { id: 'waiting', label: tr('galaxy.waiting') },
  { id: 'gap', label: tr('galaxy.gap') },
  { id: 'ready', label: tr('galaxy.ready') },
  { id: 'approved', label: tr('galaxy.approved') },
  { id: 'draft', label: tr('galaxy.draft') },
  { id: 'idea', label: tr('galaxy.idea') },
  { id: 'done', label: tr('galaxy.done') },
]

const KIND_LABELS: Record<string, string> = {
  project: tr('galaxy.project'), part: tr('galaxy.part'), outcome: tr('galaxy.feature'), plan: tr('galaxy.plan2'), task: tr('galaxy.task'), screen: tr('galaxy.screen'), table: tr('galaxy.table'),
  flow: tr('galaxy.flow'), technology: tr('galaxy.technology'),
}

export const stateLabel = (state: GalaxyState) => STATES.find(s => s.id === state)?.label ?? state
export const kindLabel = (kind: string) => KIND_LABELS[kind] ?? kind.charAt(0).toUpperCase() + kind.slice(1)

/** A link read from its start, and from its end. */
export const LINK_WORDS: Record<GalaxyLinkKind, [string, string]> = {
  needs: [tr('galaxy.needs'), tr('galaxy.neededBy')],
  serves: [tr('galaxy.serves'), tr('galaxy.servedBy')],
  leads_to: [tr('galaxy.leadsTo'), tr('galaxy.reachedFrom')],
  references: [tr('galaxy.references'), tr('galaxy.referencedBy')],
  builds: [tr('galaxy.builds'), tr('galaxy.builtBy')],
}

export type Model = {
  core: GalaxyNode
  nodes: GalaxyNode[]
  byId: Map<string, GalaxyNode>
  children: Map<string, GalaxyNode[]>
  links: GalaxyLink[]
}

export function buildModel(galaxy: Galaxy): Model {
  const core: GalaxyNode = {
    id: CORE_ID, kind: 'project', parent: null, title: galaxy.project.name,
    state: overall(galaxy.nodes), progress: null, ref: {},
  }
  const byId = new Map<string, GalaxyNode>([[CORE_ID, core]])
  for (const node of galaxy.nodes) byId.set(node.id, node)
  // A missing parent, or a ring of parents, hangs from the project rather than vanishing.
  const rooted = new Map<string, boolean>([[CORE_ID, true]])
  const reaches = (node: GalaxyNode, seen: Set<string>): boolean => {
    const known = rooted.get(node.id)
    if (known !== undefined) return known
    if (seen.has(node.id)) return false
    seen.add(node.id)
    const parent = node.parent === null ? core : byId.get(node.parent)
    const ok = parent !== undefined && reaches(parent, seen)
    rooted.set(node.id, ok)
    return ok
  }
  const children = new Map<string, GalaxyNode[]>()
  for (const node of galaxy.nodes) {
    const parent = node.parent !== null && reaches(node, new Set()) ? node.parent : CORE_ID
    const list = children.get(parent)
    if (list) list.push(node)
    else children.set(parent, [node])
  }
  return { core, nodes: galaxy.nodes, byId, children, links: galaxy.links.filter(l => byId.has(l.from) && byId.has(l.to)) }
}

/** The most urgent state anywhere, as the centre shows it. */
function overall(nodes: GalaxyNode[]): GalaxyState {
  const present = new Set(nodes.map(n => n.state))
  if (present.size === 0) return 'idea'
  return STATES.find(s => present.has(s.id))?.id ?? 'idea'
}

/** From the project down to `id`, both included. */
export function pathTo(model: Model, id: string): GalaxyNode[] {
  const path: GalaxyNode[] = []
  const seen = new Set<string>()
  let node = model.byId.get(id)
  while (node && node.id !== CORE_ID && !seen.has(node.id)) {
    seen.add(node.id)
    path.unshift(node)
    node = node.parent === null ? undefined : model.byId.get(node.parent)
  }
  return [model.core, ...path]
}

export type Filter = { kinds: ReadonlySet<string>; states: ReadonlySet<GalaxyState> }

/** An empty set hides nothing. */
export function matches(filter: Filter, node: GalaxyNode): boolean {
  return (filter.kinds.size === 0 || filter.kinds.has(node.kind)) &&
    (filter.states.size === 0 || filter.states.has(node.state))
}

/** Folds the spellings an Arabic reader treats as one: vowel marks, the hamza forms, and the two endings. */
function fold(text: string): string {
  return text.toLowerCase().normalize('NFKD').replace(/[\p{Mn}\u0640]/gu, '')
    .replace(/ٱ/gu, 'ا').replace(/ى/gu, 'ي').replace(/ة/gu, 'ه')
}

export function search(model: Model, query: string, limit = 8): GalaxyNode[] {
  const q = fold(query.trim())
  if (q === '') return []
  const starts: GalaxyNode[] = []
  const holds: GalaxyNode[] = []
  for (const node of model.nodes) {
    const at = fold(node.title).indexOf(q)
    if (at === 0) starts.push(node)
    else if (at > 0) holds.push(node)
    if (starts.length >= limit) break
  }
  return [...starts, ...holds].slice(0, limit)
}

/** The node whose inside shows `id`: a part itself, what an item orbits, a task's plan's part. */
export function holderOf(model: Model, id: string): string {
  const path = pathTo(model, id)
  for (let i = path.length - 1; i >= 0; i--) if (path[i]!.kind === 'part') return path[i]!.id
  return CORE_ID
}
