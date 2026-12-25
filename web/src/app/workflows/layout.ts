// Every node's size is decided here, from the lines it will show, and handed
// to React Flow as a fixed `width` and `height`: the box dagre spaced is the
// box drawn, so nothing overlaps, and the edges can be drawn before (or, in a
// test, without) the browser measures anything.

import { taskLabel } from '@/api/task-label'
import dagre from '@dagrejs/dagre'
import { type Edge, type Node, type NodeHandle, Position } from '@xyflow/react'
import type { Plan, PlanLink, PlanTask } from '@/api/workflows'
import type { TaskState } from '../task-state'
import { type LinkedNode, type MissingNode, linkedLayout, parentName } from './linked-layout'

type LinkKind = PlanLink['kind']

export interface StartData extends Record<string, unknown> {
  title: string
  goal: string
}

/** What a task node shows, decided here so its height is known. */
export interface TaskData extends Record<string, unknown> {
  task: PlanTask
  /** Marks tasks named in `last_edit.changed_tasks` so the latest changes are visible. Only a version made
   * from an earlier one has changes: in a first version everything is new. */
  changed: boolean
  /** Set by `markTasks` for the task the graph centres; never by the layout. */
  focused?: boolean
  /** Set by `markTasks` where the page knows how the task stands; never by the layout. */
  state?: TaskState
  /** The paths it writes, at most `MAX_WRITES` of them. */
  writes: string[]
  /** How many more paths it writes than `writes` shows. */
  moreWrites: number
  /** "needs T1, T2", or `null` when it needs nothing. */
  needs: string | null
  /** One "N part(s) wait for T8" per `completes_after` link. */
  waits: string[]
  /** The names behind `needs`, so a screen words the line in its own language. */
  needNames: string[]
  /** The count and name behind each of `waits`. */
  waitList: { count: number; name: string }[]
}

export type StartNode = Node<StartData, 'start'>
export type TaskNode = Node<TaskData, 'task'>
export type PlanNode = StartNode | TaskNode | LinkedNode | MissingNode

export interface LinkData extends Record<string, unknown> {
  /** `start` for the faint edge from the start node to a task nothing precedes. */
  kind: LinkKind | 'start' | 'phase_order' | 'phase_wait'
  label: string
  broken?: boolean
  sourceYOffset?: number
  targetYOffset?: number
  stepPosition?: number
}

export type PlanEdge = Edge<LinkData, 'link'>

const TASK_WIDTH = 256
const START_WIDTH = 256
/** Border, padding, the `T4` row, the title and two lines of goal. */
const TASK_BASE_HEIGHT = 98
/** The gap above the detail lines. */
const DETAILS_GAP = 6
/** One detail line: a path, the needs, one wait. */
const LINE_HEIGHT = 16
/** Border, padding, the "Plan" row, the title and three lines of goal. */
const START_HEIGHT = 114
const MAX_WRITES = 3
/** How far a lone column's box moves off the line, up or down. */
const STAGGER = 46

export function taskNodeId(number: number): string {
  return `t${number}`
}

function linkId(link: Pick<PlanLink, 'kind' | 'after' | 'task'>): string {
  const after = typeof link.after === 'number' ? link.after : `${link.after.plan_id}-t${link.after.task}`
  return `${link.kind}-${after}-${link.task}`
}

/** "1 part waits for T8", "2 parts wait for T8". */
function waitsFor(count: number, after: number | string): string {
  const name = typeof after === 'number' ? taskLabel(after) : after
  return count === 1 ? `1 part waits for ${name}` : `${count} parts wait for ${name}`
}

/** The plan's nodes and edges, placed left to right: a task is always right
 * of every task it waits for. Deterministic: the same plan lays out the same. */
export function layoutPlan(plan: Plan): { nodes: PlanNode[]; edges: PlanEdge[] } {
  const changed = new Set(plan.previous == null ? [] : plan.last_edit?.changed_tasks ?? [])
  const start: StartNode = {
    id: 'start',
    type: 'start',
    position: { x: 0, y: 0 },
    data: { title: plan.title, goal: plan.goal },
    width: START_WIDTH,
    height: START_HEIGHT,
  }
  const tasks = plan.tasks.map((task) =>
    taskNode(task, plan, changed.has(task.number)),
  )

  const known = new Set(plan.tasks.map((t) => t.number))
  const links = plan.links.filter((l): l is PlanLink & { after: number } =>
    typeof l.after === 'number' && known.has(l.task) && known.has(l.after))
  const related = linkedLayout(plan)
  const preceded = new Set([...links.map((l) => l.task), ...related.edges.map(edge =>
    edge.target.startsWith('t') ? Number(edge.target.slice(1)) : -1)])
  const edges: PlanEdge[] = [
    ...plan.tasks
      .filter((t) => !preceded.has(t.number))
      .map((t) => edge('start', taskNodeId(t.number), `start-${t.number}`, 'start', '')),
    ...links.map((l) =>
      edge(taskNodeId(l.after), taskNodeId(l.task), linkId(l), l.kind, l.label),
    ),
    ...related.edges,
  ]

  const nodes: PlanNode[] = [start, ...tasks, ...related.nodes]
  placeGraph(nodes, edges)
  return { nodes, edges }
}

function taskNode(task: PlanTask, plan: Plan, changed: boolean): TaskNode {
  const own = plan.links.filter((l) => l.task === task.number)
  const needs = own.filter((l) => l.kind === 'needs').map((l) => parentName(l.after, plan.linked_tasks))
  const waitList = own
    .filter((l) => l.kind === 'completes_after')
    .map((l) => ({ count: Math.max(l.waiting_items?.length ?? 0, 1), name: parentName(l.after, plan.linked_tasks) }))
  const waits = waitList.map((w) => waitsFor(w.count, w.name))
  const writes = task.writes.slice(0, MAX_WRITES)
  const moreWrites = task.writes.length - writes.length
  const data: TaskData = {
    task,
    changed,
    writes,
    moreWrites,
    needs: needs.length === 0 ? null : `needs ${needs.join(', ')}`,
    waits,
    needNames: needs,
    waitList,
  }
  const lines = writes.length + (moreWrites > 0 ? 1 : 0) + (data.needs === null ? 0 : 1) + waits.length
  return {
    id: taskNodeId(task.number),
    type: 'task',
    position: { x: 0, y: 0 },
    data,
    width: TASK_WIDTH,
    height: TASK_BASE_HEIGHT + (lines === 0 ? 0 : DETAILS_GAP + lines * LINE_HEIGHT),
  }
}

function edge(source: string, target: string, id: string, kind: LinkData['kind'], label: string): PlanEdge {
  return { id, source, target, type: 'link', data: { kind, label } }
}

/** Runs dagre over the fixed sizes and writes each node's top-left corner and
 * its handles (in the middle of its left and right sides). */
export function placeGraph(nodes: Node[], edges: PlanEdge[]): void {
  const graph = new dagre.graphlib.Graph()
  // Wide rank gaps: an edge's label sits halfway between two columns.
  graph.setGraph({ rankdir: 'LR', nodesep: 68, ranksep: 172, marginx: 0, marginy: 0 })
  graph.setDefaultEdgeLabel(() => ({}))
  for (const node of nodes) graph.setNode(node.id, { width: node.width, height: node.height })
  for (const e of edges) graph.setEdge(e.source, e.target)
  dagre.layout(graph)
  const centre = (id: string) => graph.node(id) as { x: number; y: number }
  firstTaskOnTop(nodes, centre)
  stagger(nodes, centre)

  const nodeMap = new Map<string, { x: number; y: number; width: number; height: number }>()
  for (const node of nodes) {
    const width = node.width ?? 0
    const height = node.height ?? 0
    const { x, y } = graph.node(node.id)
    // Fixed layout dimensions are authoritative, including after a controlled
    // nodes replacement; React Flow's fit queue requires measured dimensions.
    node.measured = { width, height }
    node.position = { x: x - width / 2, y: y - height / 2 }
    node.handles = handles(width, height)
    nodeMap.set(node.id, { x, y, width, height })
  }

  // 1. Multi-pin outgoing Y offsets (distribute departure points along source node's height)
  const outgoing = new Map<string, PlanEdge[]>()
  for (const e of edges) {
    const list = outgoing.get(e.source) ?? []
    list.push(e)
    outgoing.set(e.source, list)
  }
  for (const [sourceId, list] of outgoing.entries()) {
    list.sort((a, b) => {
      const targetA = nodeMap.get(a.target)?.y ?? 0
      const targetB = nodeMap.get(b.target)?.y ?? 0
      return targetA - targetB
    })
    const count = list.length
    const sourceNode = nodeMap.get(sourceId)
    const maxHeight = (sourceNode?.height ?? 100) * 0.7
    const step = count > 1 ? Math.min(20, maxHeight / (count - 1)) : 0
    list.forEach((e, idx) => {
      if (e.data) {
        e.data.sourceYOffset = (idx - (count - 1) / 2) * step
      }
    })
  }

  // 2. Multi-pin incoming Y offsets (distribute arrival points along target node's height)
  const incoming = new Map<string, PlanEdge[]>()
  for (const e of edges) {
    const list = incoming.get(e.target) ?? []
    list.push(e)
    incoming.set(e.target, list)
  }
  for (const [targetId, list] of incoming.entries()) {
    list.sort((a, b) => {
      const sourceA = nodeMap.get(a.source)?.y ?? 0
      const sourceB = nodeMap.get(b.source)?.y ?? 0
      return sourceA - sourceB
    })
    const count = list.length
    const targetNode = nodeMap.get(targetId)
    const maxHeight = (targetNode?.height ?? 100) * 0.7
    const step = count > 1 ? Math.min(20, maxHeight / (count - 1)) : 0
    list.forEach((e, idx) => {
      if (e.data) {
        e.data.targetYOffset = (idx - (count - 1) / 2) * step
      }
    })
  }

  // 3. Channel lanes: distribute vertical turn position across edges in each column gap
  const channels = new Map<string, PlanEdge[]>()
  for (const e of edges) {
    const s = nodeMap.get(e.source)
    const t = nodeMap.get(e.target)
    if (!s || !t) continue
    const key = `${Math.round(s.x)}->${Math.round(t.x)}`
    const list = channels.get(key) ?? []
    list.push(e)
    channels.set(key, list)
  }
  for (const list of channels.values()) {
    list.sort((a, b) => {
      const sa = nodeMap.get(a.source)?.y ?? 0
      const ta = nodeMap.get(a.target)?.y ?? 0
      const sb = nodeMap.get(b.source)?.y ?? 0
      const tb = nodeMap.get(b.target)?.y ?? 0
      return (sa + ta) - (sb + tb)
    })
    const count = list.length
    list.forEach((e, idx) => {
      if (e.data) {
        e.data.stepPosition = count === 1 ? 0.5 : 0.2 + (0.6 * (idx + 0.5)) / count
      }
    })
  }
}

/** Dagre may stack a column from its last task up, and a person reads a plan from its first task down.
 * When most neighbours in the columns stand against the plan's order the whole drawing is turned over,
 * which keeps every gap and every crossing as dagre chose them. */
export function firstTaskOnTop(nodes: Node[], centre: (id: string) => { x: number; y: number }): void {
  const columns = new Map<number, { number: number; y: number }[]>()
  for (const node of nodes) {
    const number = /^t(\d+)$/.exec(node.id)?.[1]
    if (number === undefined) continue
    const { x, y } = centre(node.id)
    const key = Math.round(x)
    columns.set(key, [...(columns.get(key) ?? []), { number: Number(number), y }])
  }
  let turned = 0
  for (const column of columns.values()) {
    column.sort((a, b) => a.y - b.y)
    column.slice(1).forEach((below, i) => { turned += column[i]!.number > below.number ? 1 : -1 })
  }
  if (turned <= 0) return
  const middles = nodes.map((node) => centre(node.id))
  const sum = Math.min(...middles.map((m) => m.y)) + Math.max(...middles.map((m) => m.y))
  for (const middle of middles) middle.y = sum - middle.y
}

/** A column holding one task alternates above and below the line, so a long
 * chain does not sit on one flat row. The start and any column of two or more
 * stay where dagre put them; a lone box has the whole column to itself, so
 * moving it cannot overlap another. */
function stagger(nodes: Node[], centre: (id: string) => { x: number; y: number }): void {
  const columns = new Map<number, Node[]>()
  for (const node of nodes) {
    const key = Math.round(centre(node.id).x)
    columns.set(key, [...(columns.get(key) ?? []), node])
  }
  let index = 0
  for (const [, column] of [...columns.entries()].sort((a, b) => a[0] - b[0])) {
    const [only] = column
    if (column.length !== 1 || only === undefined || only.id === 'start') continue
    index += 1
    centre(only.id).y += index % 2 === 1 ? -STAGGER : STAGGER
  }
}

export function handles(width: number, height: number): NodeHandle[] {
  return [
    { type: 'target', position: Position.Left, x: 0, y: height / 2, width: 1, height: 1 },
    { type: 'source', position: Position.Right, x: width - 1, y: height / 2, width: 1, height: 1 },
  ]
}
