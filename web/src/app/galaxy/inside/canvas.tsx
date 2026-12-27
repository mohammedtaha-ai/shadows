// One job: a drawing on a surface that pans and zooms, read from the top like a page.
import { tr } from '@/i18n'
import '@xyflow/react/dist/style.css'
import {
  BaseEdge, getSmoothStepPath, Handle, MarkerType, Position, ReactFlow, ReactFlowProvider, useReactFlow,
  type Edge, type EdgeProps, type Node, type NodeProps,
} from '@xyflow/react'
import { Maximize, Minus, Plus } from 'lucide-react'
import { useCallback, useEffect, useMemo, useRef, type CSSProperties } from 'react'
import { THEME } from '../../workflows/flow-theme'
import { CardFace } from './cards'
import type { Card, Drawing, Line, Placed } from './place'
import { useDrawn } from './drawn'

const SIDES = [['top', Position.Top], ['bottom', Position.Bottom], ['left', Position.Left], ['right', Position.Right]] as const

function CardNode({ data }: NodeProps<Node<{ card: Card }>>) {
  return (
    <div className="h-full w-full text-foreground">
      <CardFace card={data.card} />
      {SIDES.map(([id, position]) => <Handle key={`t-${id}`} id={id} type="target" position={position} isConnectable={false} className="!min-h-0 !min-w-0 opacity-0" />)}
      {SIDES.map(([id, position]) => <Handle key={`s-${id}`} id={id} type="source" position={position} isConnectable={false} className="!min-h-0 !min-w-0 opacity-0" />)}
    </div>
  )
}

/** A layer's arrows share one lane beside the bands, so they never cross a band. */
function LaneEdge({ sourceX, sourceY, targetX, targetY, markerEnd, style, data }: EdgeProps<Edge<{ lane: number }>>) {
  const x = data?.lane ?? sourceX
  return <BaseEdge path={`M${sourceX},${sourceY} H${x - 6} Q${x},${sourceY} ${x},${sourceY + 6} V${targetY - 6} Q${x},${targetY} ${x - 6},${targetY} H${targetX}`} markerEnd={markerEnd} style={style} />
}
function StepEdge({ sourceX, sourceY, targetX, targetY, sourcePosition, targetPosition, markerEnd, markerStart, style }: EdgeProps) {
  const [path] = getSmoothStepPath({ sourceX, sourceY, targetX, targetY, sourcePosition, targetPosition, borderRadius: 12 })
  return <BaseEdge path={path} markerEnd={markerEnd} markerStart={markerStart} style={style} />
}
const nodeTypes = { card: CardNode }
const edgeTypes = { lane: LaneEdge, step: StepEdge }

/** The two sides that face each other. */
function sides(from: Placed, to: Placed): [string, string] {
  if (to.x >= from.x + from.width) return ['right', 'left']
  if (to.x + to.width <= from.x) return ['left', 'right']
  return to.y >= from.y ? ['bottom', 'top'] : ['top', 'bottom']
}

export function Canvas({ drawing, label }: { drawing: Drawing; label: string }) {
  return <ReactFlowProvider><Surface drawing={drawing} label={label} /></ReactFlowProvider>
}

const PAD = 16
// The page's own sky shows behind the cards.
const SURFACE = { ...THEME, '--xy-background-color': 'transparent' } as CSSProperties

function Surface({ drawing, label }: { drawing: Drawing; label: string }) {
  const { focus, selected } = useDrawn()
  const flow = useReactFlow()
  const frame = useRef<HTMLDivElement>(null)
  const nodes = useMemo(() => drawing.cards.map((c): Node<{ card: Card }> => ({
    id: c.id, type: 'card', position: { x: c.x, y: c.y }, data: { card: c.card },
    width: c.width, height: c.height, measured: { width: c.width, height: c.height },
    draggable: false, selectable: false, focusable: false, connectable: false,
  })), [drawing])
  const byId = useMemo(() => new Map(drawing.cards.map(c => [c.id, c])), [drawing])
  const edges = drawing.lines.flatMap((line: Line): Edge[] => {
    const from = byId.get(line.from)
    const to = byId.get(line.to)
    if (!from || !to) return []
    const on = focus === line.from || focus === line.to
    const color = on ? 'var(--accent-line)' : 'var(--faint-foreground)'
    const [sourceHandle, targetHandle] = line.kind === 'may' ? ['right', 'right'] : sides(from, to)
    const marker = { type: MarkerType.ArrowClosed, color, width: 16, height: 16 }
    return [{
      id: line.id, source: line.from, target: line.to, sourceHandle, targetHandle,
      type: line.kind === 'may' ? 'lane' : 'step', data: { lane: line.lane },
      markerEnd: marker, markerStart: line.both ? marker : undefined,
      zIndex: on ? 1 : 0,
      style: { stroke: color, strokeWidth: on ? 2 : 1.2, opacity: on ? 1 : focus === null ? 0.75 : 0.35 },
    }]
  })

  /** Full size where it fits, never larger, from the top. */
  const home = (duration = 0) => {
    const width = frame.current?.clientWidth || window.innerWidth
    const zoom = Math.min(1, Math.max(0.45, (width - PAD * 2) / drawing.width))
    void flow.setViewport({ x: Math.max(PAD, (width - drawing.width * zoom) / 2), y: PAD, zoom }, { duration })
  }
  useEffect(() => {
    const element = frame.current
    if (!element || typeof ResizeObserver === 'undefined') return
    let width = element.clientWidth
    const watcher = new ResizeObserver(() => {
      if (element.clientWidth === width) return
      width = element.clientWidth
      // The card opening or closing moves the drawing sideways only.
      const { y, zoom } = flow.getViewport()
      void flow.setViewport({ x: Math.max(PAD, (width - drawing.width * zoom) / 2), y, zoom })
    })
    watcher.observe(element)
    return () => watcher.disconnect()
  }, [drawing.width, flow])
  /** Brings a card picked elsewhere (the finder, the side card, a link) into view. */
  const reveal = useCallback((id: string | null, duration: number) => {
    const card = id === null ? undefined : byId.get(id)
    const element = frame.current
    if (!card || !element) return
    const { x, y, zoom } = flow.getViewport()
    const top = card.y * zoom + y
    if (top >= 0 && top + Math.min(card.height * zoom, element.clientHeight) <= element.clientHeight) return
    void flow.setViewport({ x, y: element.clientHeight / 3 - card.y * zoom, zoom }, { duration })
  }, [byId, flow])
  useEffect(() => { reveal(selected, 250) }, [selected, reveal])

  return (
    <div ref={frame} role="group" aria-label={label} tabIndex={0} className="relative h-full min-h-0 w-full outline-none focus-visible:ring-2 focus-visible:ring-ring/60 focus-visible:ring-inset"
      onFocusCapture={event => {
        const id = (event.target as HTMLElement).closest('.react-flow__node')?.getAttribute('data-id')
        const card = id ? byId.get(id) : undefined
        if (!card || !frame.current || !(event.target as HTMLElement).matches(':focus-visible')) return
        const { x, y, zoom } = flow.getViewport()
        const box = (event.target as HTMLElement).getBoundingClientRect()
        const view = frame.current.getBoundingClientRect()
        if (box.top < view.top || box.bottom > view.bottom) void flow.setViewport({ x, y: y - (box.top - view.top - view.height / 3), zoom })
      }}
      onKeyDown={event => {
        const step = { ArrowUp: [0, 80], ArrowDown: [0, -80], ArrowLeft: [80, 0], ArrowRight: [-80, 0] }[event.key]
        const { x, y, zoom } = flow.getViewport()
        if (step) void flow.setViewport({ x: x + step[0]!, y: y + step[1]!, zoom })
        else if (event.key === '+' || event.key === '=') void flow.zoomIn()
        else if (event.key === '-') void flow.zoomOut()
        else if (event.key === '0') void flow.fitView({ padding: 0.04 })
        else return
        event.preventDefault()
      }}>
      <ReactFlow nodes={nodes} edges={edges} nodeTypes={nodeTypes} edgeTypes={edgeTypes} style={SURFACE} onInit={() => { home(); reveal(selected, 0) }}
        minZoom={0.15} maxZoom={1.6} nodesDraggable={false} nodesConnectable={false} elementsSelectable={false} nodesFocusable={false} edgesFocusable={false}
        panOnScroll zoomOnDoubleClick={false} proOptions={{ hideAttribution: true }}
        translateExtent={[[-drawing.width, -200], [drawing.width * 2, drawing.height + 400]]} />
      <div className="absolute right-3 bottom-3 flex gap-1 rounded-xl border border-border bg-card/90 p-1 shadow-sm">
        <Tool label={tr('galaxy.zoomIn')} onClick={() => void flow.zoomIn()}><Plus aria-hidden className="size-4" /></Tool>
        <Tool label={tr('galaxy.zoomOut')} onClick={() => void flow.zoomOut()}><Minus aria-hidden className="size-4" /></Tool>
        <Tool label={tr('galaxy.fitAll')} onClick={() => void flow.fitView({ padding: 0.04, duration: 250 })}><Maximize aria-hidden className="size-4" /></Tool>
      </div>
    </div>
  )
}

function Tool({ label, onClick, children }: { label: string; onClick: () => void; children: React.ReactNode }) {
  return (
    <button type="button" aria-label={label} title={label} onClick={onClick}
      className="grid size-7 place-items-center rounded-lg text-muted-foreground outline-none hover:bg-accent-line/10 hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring">
      {children}
    </button>
  )
}
