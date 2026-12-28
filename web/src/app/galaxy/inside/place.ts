// One job: where each card of a drawing stands. Every card has a fixed size, so none can overlap.
import { tr } from '@/i18n'
import dagre from '@dagrejs/dagre'
import type { GalaxyNode } from '@/api/galaxy'
import type { Box, LayerBand, PartScope, PlanWork, Relation, RootScope, Screen, Table, Feature } from './scope'

export type Card =
  | { type: 'header'; node: GalaxyNode; about: string; kind: string | null }
  | { type: 'title'; text: string; count?: string }
  | { type: 'layer'; layer: LayerBand }
  | { type: 'table'; table: Table }
  | { type: 'screen'; screen: Screen; width: number }
  | { type: 'feature'; feature: Feature }
  | { type: 'plans'; title: string; plans: PlanWork[] }
  | { type: 'list'; title: string; nodes: GalaxyNode[] }
  | { type: 'box'; box: Box }
  | { type: 'link'; node: GalaxyNode; words: string }

export type Placed = { id: string; x: number; y: number; width: number; height: number; card: Card }
export type Line = { id: string; from: string; to: string; kind: 'may' | 'rel' | 'way' | 'use'; both?: boolean; lane?: number }
export type Drawing = { cards: Placed[]; lines: Line[]; width: number; height: number }

export const SIZE = {
  gap: 16, section: 36, title: 28, header: 118, headerNarrow: 150,
  layer: 58, layerGap: 8, lane: 14,
  table: 236, row: 22, tableHead: 40, rows: 5,
  screen: 220, screenHeight: 186,
  feature: 330, task: 28, plan: 26, box: 280, boxHeight: 160, chip: 30,
} as const

export function tableHeight(table: Table) {
  return SIZE.tableHead + Math.min(table.columns.length, SIZE.rows) * SIZE.row + 8
}

/** Task chips wrap inside their card, so its height follows the card's width. */
export function plansHeight(plans: PlanWork[], width: number) {
  const across = Math.max(1, Math.floor((width - 24) / SIZE.task))
  return plans.reduce((sum, plan) => sum + SIZE.plan + Math.ceil(plan.tasks.length / across) * SIZE.task + 4, 0)
}

export function boxHeight(box: Box, width: number) {
  const across = Math.max(1, Math.floor((width - 24) / 130))
  return SIZE.boxHeight + Math.ceil(box.inside.length / across) * SIZE.chip
}

type Item = { id: string; width: number; height: number; card: Card }

/** Linked cards in ranks, then the lone ones, packed into rows no wider than `width`. */
function graph(items: Item[], links: Relation[], width: number, direction: 'LR' | 'TB'): { cards: Placed[]; height: number } {
  const root = new Map(items.map(item => [item.id, item.id]))
  const find = (id: string): string => root.get(id) === id ? id : find(root.get(id)!)
  for (const link of links) root.set(find(link.from), find(link.to))
  const groups = new Map<string, Item[]>()
  for (const item of items) groups.set(find(item.id), [...(groups.get(find(item.id)) ?? []), item])

  // A narrow view reads one card under the other.
  const narrow = width < 560
  const blocks: { cards: Placed[]; width: number; height: number }[] = []
  for (const group of [...groups.values()].sort((a, b) => b.length - a.length)) {
    if (group.length === 1 || narrow) {
      for (const item of group) blocks.push({ cards: [{ ...item, x: 0, y: 0 }], width: item.width, height: item.height })
      continue
    }
    let drawn = ranked(group, links, direction)
    if (drawn.width > width) {
      const other = ranked(group, links, direction === 'LR' ? 'TB' : 'LR')
      if (other.width < drawn.width) drawn = other
    }
    blocks.push(drawn)
  }

  const rows: (typeof blocks)[] = []
  let used = 0
  for (const block of blocks) {
    const row = rows.at(-1)
    if (row && used + SIZE.gap * 2 + block.width <= width) {
      row.push(block)
      used += SIZE.gap * 2 + block.width
    } else {
      rows.push([block])
      used = block.width
    }
  }
  const cards: Placed[] = []
  let y = 0
  for (const row of rows) {
    let x = 0
    for (const block of row) {
      cards.push(...block.cards.map(card => ({ ...card, x: card.x + x, y: card.y + y })))
      x += block.width + SIZE.gap * 2
    }
    y += Math.max(...row.map(block => block.height)) + SIZE.gap
  }
  return { cards, height: Math.max(0, y - SIZE.gap) }
}

function ranked(items: Item[], links: Relation[], direction: 'LR' | 'TB') {
  const g = new dagre.graphlib.Graph().setDefaultEdgeLabel(() => ({}))
  g.setGraph({ rankdir: direction, nodesep: SIZE.gap * 1.5, ranksep: 48 })
  for (const item of items) g.setNode(item.id, { width: item.width, height: item.height })
  const ids = new Set(items.map(item => item.id))
  for (const link of links) if (ids.has(link.from) && ids.has(link.to)) g.setEdge(link.from, link.to)
  dagre.layout(g)
  const at = items.map(item => {
    const { x, y } = g.node(item.id)
    return { ...item, x: x - item.width / 2, y: y - item.height / 2 }
  })
  const left = Math.min(...at.map(c => c.x))
  const top = Math.min(...at.map(c => c.y))
  const cards = at.map(c => ({ ...c, x: c.x - left, y: c.y - top }))
  return { cards, width: Math.max(...cards.map(c => c.x + c.width)), height: Math.max(...cards.map(c => c.y + c.height)) }
}

/** Cards of different heights in columns, each under the shortest. */
function columns(cards: { id: string; card: Card; height: (width: number) => number }[], width: number, most: number) {
  const count = Math.max(1, Math.min(cards.length, Math.floor((width + SIZE.gap) / (SIZE.feature + SIZE.gap))))
  const each = count === 1 ? Math.min(width, most) : (width - (count - 1) * SIZE.gap) / count
  const tops = Array.from({ length: count }, () => 0)
  const placed = cards.map(({ id, card, height }) => {
    const at = tops.indexOf(Math.min(...tops))
    const tall = height(each)
    const y = tops[at]!
    tops[at] = y + tall + SIZE.gap
    return { id, card, x: at * (each + SIZE.gap), y, width: each, height: tall }
  })
  return { cards: placed, height: Math.max(0, Math.max(...tops) - SIZE.gap) }
}

/** Both directions between two cards are one line with two heads. */
function pairs(links: Relation[], kind: Line['kind']): Line[] {
  const lines = new Map<string, Line>()
  for (const { from, to } of links) {
    const back = lines.get(`${to}>${from}`)
    if (back) back.both = true
    else lines.set(`${from}>${to}`, { id: `${kind}:${from}>${to}`, from, to, kind })
  }
  return [...lines.values()]
}

function canvas(width: number) {
  const cards: Placed[] = []
  const lines: Line[] = []
  let y = 0
  return {
    add(block: { cards: Placed[]; height: number }, x = 0) {
      cards.push(...block.cards.map(card => ({ ...card, x: card.x + x, y: card.y + y })))
      y += block.height
    },
    one(id: string, card: Card, height: number, w = width, x = 0) {
      cards.push({ id, card, x, y, width: w, height })
      y += height
    },
    section(text: string, count?: string) {
      y += SIZE.section
      this.one(`title:${text}`, { type: 'title', text, count }, SIZE.title)
      y += 8
    },
    space(height: number) { y += height },
    line(...more: Line[]) { lines.push(...more) },
    done: (): Drawing => ({ cards, lines, width, height: y }),
  }
}

export function placePart(node: GalaxyNode, about: string, kind: string | null, scope: PartScope, width: number): Drawing {
  const page = canvas(width)
  const narrow = width < 560
  page.one(node.id, { type: 'header', node, about, kind }, narrow ? SIZE.headerNarrow : SIZE.header)

  const edge = [...scope.usedBy.map(n => ({ node: n, words: tr('galaxy.mayUseThisPart') })), ...scope.uses.map(n => ({ node: n, words: tr('galaxy.thisPartMayUse') }))]
  if (edge.length > 0) {
    page.space(SIZE.gap)
    const across = narrow ? 1 : Math.min(4, edge.length)
    const each = narrow ? width : Math.min(320, (width - (across - 1) * SIZE.gap) / across)
    const rows = Math.ceil(edge.length / across)
    page.add({
      height: rows * 52 + (rows - 1) * 8,
      cards: edge.map((e, i) => ({
        id: `edge:${e.words}:${e.node.id}`, card: { type: 'link', ...e } as Card,
        x: (i % across) * (each + SIZE.gap), y: Math.floor(i / across) * 60, width: each, height: 52,
      })),
    })
  }

  if (scope.layers.length > 0) {
    page.section(tr('galaxy.layers2'), tr('galaxy.topMayUseWhatIsBelow'))
    const users = scope.layers.filter(layer => layer.uses.length > 0)
    const gutter = users.length * SIZE.lane + 12
    scope.layers.forEach((layer, i) => {
      if (i > 0) page.space(SIZE.layerGap)
      page.one(`layer:${layer.id}`, { type: 'layer', layer }, SIZE.layer, width - gutter)
    })
    users.forEach((layer, lane) => page.line(...layer.uses.map(used => (
      { id: `may:${layer.id}>${used}`, from: `layer:${layer.id}`, to: `layer:${used}`, kind: 'may' as const, lane: width - gutter + (lane + 1) * SIZE.lane }
    ))))
  }

  if (scope.children.length > 0) {
    page.section(tr('galaxy.partsInside'), String(scope.children.length))
    const each = Math.min(SIZE.box + 40, width)
    page.add(graph(scope.children.map(b => ({ id: b.node.id, width: each, height: boxHeight(b, each), card: { type: 'box', box: b } })), [], width, 'LR'))
  }

  if (scope.tables.length > 0) {
    page.section(tr('galaxy.tables'), String(scope.tables.length))
    page.add(graph(scope.tables.map(table => (
      { id: table.node.id, width: Math.min(SIZE.table, width), height: tableHeight(table), card: { type: 'table', table } }
    )), scope.relations.map(({ from, to }) => ({ from: to, to: from })), width, 'LR'))
    page.line(...pairs(scope.relations, 'rel'))
  }

  if (scope.screens.length > 0) {
    page.section(tr('galaxy.screens'), String(scope.screens.length))
    const each = narrow ? (width - SIZE.gap * 2) / 2 : SIZE.screen
    page.add(graph(scope.screens.map(screen => (
      { id: screen.node.id, width: each, height: SIZE.screenHeight, card: { type: 'screen', screen, width: each } }
    )), scope.ways, width, 'LR'))
    page.line(...pairs(scope.ways, 'way'))
  }

  const work = [
    ...scope.features.map(feature => ({
      id: feature.node.id, card: { type: 'feature', feature } as Card,
      height: (w: number) => 62 + plansHeight(feature.plans, w),
    })),
    ...(scope.otherPlans.length > 0 ? [{
      id: 'other-plans', card: { type: 'plans', title: scope.features.length > 0 ? tr('galaxy.otherPlansHere') : tr('galaxy.plans'), plans: scope.otherPlans } as Card,
      height: (w: number) => 44 + plansHeight(scope.otherPlans, w),
    }] : []),
  ]
  if (work.length > 0) {
    page.section(tr('galaxy.featuresAndPlans'), scope.features.length > 0 ? tr('galaxy.planned', { count: scope.features.length }) : undefined)
    page.add(columns(work, width, 520))
  }

  if (scope.unplanned.length > 0) {
    page.section(tr('galaxy.featuresWithNoPlanYet'), String(scope.unplanned.length))
    const across = Math.max(1, Math.floor(width / 320))
    const each = (width - (across - 1) * SIZE.gap) / across
    const rows = Math.ceil(scope.unplanned.length / across)
    page.add({
      height: rows * 44 - 8,
      cards: scope.unplanned.map((n, i) => ({
        id: n.id, card: { type: 'link', node: n, words: '' } as Card,
        x: (i % across) * (each + SIZE.gap), y: Math.floor(i / across) * 44, width: each, height: 36,
      })),
    })
  }
  return page.done()
}

export function placeRoot(scope: RootScope, width: number): Drawing {
  const page = canvas(width)
  const narrow = width < 560
  const each = narrow ? width : SIZE.box
  const drawn = graph(scope.boxes.map(b => ({ id: b.node.id, width: each, height: boxHeight(b, each), card: { type: 'box', box: b } })), scope.uses, width, 'TB')
  // Centred under the toolbar, rows narrower than the page included.
  const right = Math.max(0, ...drawn.cards.map(c => c.x + c.width))
  page.space(8)
  page.add(drawn, Math.max(0, (width - right) / 2))
  page.line(...pairs(scope.uses, 'use'))
  if (scope.unplaced.length > 0) {
    page.section(tr('galaxy.notPlacedInAPartYet'), String(scope.unplaced.length))
    page.one('unplaced', { type: 'list', title: '', nodes: scope.unplaced }, Math.min(360, scope.unplaced.length * 30 + 16), Math.min(520, width))
  }
  return page.done()
}
