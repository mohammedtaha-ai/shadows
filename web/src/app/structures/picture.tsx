// One job: draw a structure: parts as containers, layers as nodes, arrows for "may use". The layer
// under the pointer or focus lights what it may use and what may use it. A list on a phone.
import { Rich, tr } from '@/i18n'
import '@xyflow/react/dist/style.css'
import { BaseEdge, Controls, Handle, MarkerType, type Edge, type EdgeProps, type Node, type NodeProps, Position, ReactFlow } from '@xyflow/react'
import { cn } from 'cn'
import { useMemo, useState } from 'react'
import type { StructureContent } from '@/api/structures'
import { THEME } from '@/app/workflows/flow-theme'
import { arrowsOf, layerKey, layoutStructure, PART, refKey } from './layout'

type Tone = 'plain' | 'active' | 'uses' | 'usedBy' | 'dim'
type LayerData = { name: string; folders: string[]; tone: Tone; role: string; show: (on: boolean) => void }
type PartData = { name: string; owns: string }

const TONE: Record<Tone, string> = {
  plain: 'border-border bg-card',
  active: 'border-accent-line bg-accent text-accent-foreground',
  uses: 'border-success bg-card ring-2 ring-success/40',
  usedBy: 'border-warning bg-card ring-2 ring-warning/40',
  dim: 'border-border bg-card opacity-35',
}

function LayerNode({ data }: NodeProps<Node<LayerData>>) {
  return <button type="button" title={data.role} data-tone={data.tone}
    onMouseEnter={() => data.show(true)} onMouseLeave={() => data.show(false)} onFocus={() => data.show(true)} onBlur={() => data.show(false)}
    className={cn('nopan nodrag pointer-events-auto flex h-full w-full cursor-default flex-col items-center justify-center rounded-lg border px-2 text-[13px] font-medium shadow-sm outline-none transition-opacity focus-visible:ring-3 focus-visible:ring-ring/60', TONE[data.tone])}>
    <bdi className="max-w-full truncate">{data.name}</bdi>
    {data.folders.length > 0 && <bdi dir="ltr" className="max-w-full truncate font-mono text-[10px] font-normal text-muted-foreground">{data.folders.join(', ')}</bdi>}
    <Handle type="target" position={Position.Top} isConnectable={false} className="opacity-0" />
    <Handle type="source" position={Position.Bottom} isConnectable={false} className="opacity-0" />
    <Handle id="side" type="target" position={Position.Right} isConnectable={false} className="opacity-0" />
    <Handle id="side" type="source" position={Position.Right} isConnectable={false} className="opacity-0" />
  </button>
}
function PartNode({ data }: NodeProps<Node<PartData>>) {
  return <div className="h-full w-full rounded-2xl border border-accent-line/30 bg-muted/35 px-3 pt-1.5" title={data.owns}>
    <p dir="auto" className="truncate text-sm font-semibold text-foreground">{data.name}</p>
  </div>
}
const nodeTypes = { layer: LayerNode, part: PartNode }

function LaneEdge({ sourceX, sourceY, targetX, targetY, markerEnd, style, data }: EdgeProps<Edge<{ x: number }>>) {
  const x = data?.x ?? sourceX
  return <BaseEdge path={`M${sourceX},${sourceY} H${x - 10} Q${x},${sourceY} ${x},${sourceY + 10} V${targetY - 10} Q${x},${targetY} ${x - 10},${targetY} H${targetX}`} markerEnd={markerEnd} style={style} />
}
const edgeTypes = { lane: LaneEdge }

export function StructurePicture({ content, folders = {}, label }: {
  content: StructureContent; folders?: Record<string, string[]>; label: string
}) {
  const [hovered, setActive] = useState<string>()
  const layout = useMemo(() => layoutStructure(content, folders), [content, folders])
  const known = new Set(layout.boxes.flatMap(box => box.layers.map(layer => layer.key)))
  const active = hovered !== undefined && known.has(hovered) ? hovered : undefined
  const uses = new Set(layout.arrows.filter(arrow => arrow.from === active).map(arrow => arrow.to))
  const usedBy = new Set(layout.arrows.filter(arrow => arrow.to === active).map(arrow => arrow.from))
  const specs = new Map(content.parts.flatMap(part => part.layers.map(layer => [layerKey(part.name, layer.id), layer] as const)))
  const toneOf = (key: string): Tone => active === undefined ? 'plain' : key === active ? 'active'
    : uses.has(key) ? 'uses' : usedBy.has(key) ? 'usedBy' : 'dim'

  const nodes: Node[] = layout.boxes.flatMap(box => [
    { id: `part:${box.name}`, type: 'part', position: { x: box.x, y: box.y }, width: box.width, height: box.height, style: { pointerEvents: 'none' as const },
      data: { name: box.name, owns: content.parts.find(part => part.name === box.name)?.owns ?? '' } },
    ...box.layers.map(layer => ({ id: layer.key, type: 'layer', position: { x: box.x + layer.x, y: box.y + layer.y }, width: layer.width, height: layer.height, zIndex: 2,
      data: { name: layer.id, folders: folders[layer.key] ?? [], tone: toneOf(layer.key), role: specs.get(layer.key)?.role ?? '',
        show: (on: boolean) => setActive(on ? layer.key : undefined) } })),
  ])
  const laneX = (key: string, lane: number) => {
    const box = layout.boxes.find(box => key.startsWith(`${box.name}/`))
    return box ? box.x + box.width - PART.pad / 2 - lane * PART.lane : 0
  }
  const edges: Edge[] = layout.arrows.map(arrow => {
    const lit = arrow.from === active ? 'var(--success)' : arrow.to === active ? 'var(--warning)' : undefined
    const color = lit ?? 'var(--muted-foreground)'
    return { id: `${arrow.from}>${arrow.to}`, source: arrow.from, target: arrow.to, focusable: false,
      ...(arrow.lane === undefined ? {} : { type: 'lane', sourceHandle: 'side', targetHandle: 'side', data: { x: laneX(arrow.from, arrow.lane) } }), zIndex: lit ? 3 : 1,
      markerEnd: { type: MarkerType.ArrowClosed, width: 14, height: 14, color },
      style: { stroke: color, strokeWidth: lit ? 2.5 : 1.25, opacity: lit ? 1 : active === undefined ? 0.45 : 0.08 } }
  })
  const spec = active === undefined ? undefined : specs.get(active)
  // Within the same part its name would only repeat.
  const own = active?.slice(0, active.indexOf('/') + 1) ?? ''
  const names = (keys: Set<string>) => [...keys].map(key => key.startsWith(own) ? key.slice(own.length) : key.replace('/', ' · ')).join(', ') || 'nothing'
  const tall = Math.min(Math.max(layout.height + 60, 320), 720)

  return <section aria-label={label} className="space-y-2">
    <div className="hidden overflow-hidden rounded-2xl border border-border bg-card/40 sm:block" style={{ height: tall }}>
      <ReactFlow key={`${layout.boxes.map(box => `${box.name}:${box.layers.length}`).join()} ${layout.width}x${layout.height}`} nodes={nodes} edges={edges} nodeTypes={nodeTypes} edgeTypes={edgeTypes}
        nodesDraggable={false} nodesConnectable={false} nodesFocusable={false} edgesFocusable={false} elementsSelectable={false}
        zoomOnScroll={false} preventScrolling={false} fitView fitViewOptions={{ padding: 0.06, maxZoom: 1.1 }} minZoom={0.3} style={THEME}>
        <Controls showInteractive={false} />
      </ReactFlow>
    </div>
    <p role="status" className="hidden min-h-10 text-sm text-muted-foreground sm:block">
      {active === undefined || spec === undefined
        ? tr('structures.arrowsMeanMayUsePointAtA')
        : <><bdi dir="auto" className="font-semibold text-foreground">{spec.id}</bdi>: <span dir="auto">{spec.role}</span>{' '}
          <span className="text-success"><Rich text="structures.mayUse2" values={{ uses: names(uses) }} parts={{ bdi: <bdi /> }} /></span>{' '}
          <span className="text-warning"><Rich text="structures.usedBy" values={{ usedBy: names(usedBy) }} parts={{ bdi: <bdi /> }} /></span></>}
    </p>
    <LayerList content={content} folders={folders} />
  </section>
}

function LayerList({ content, folders }: { content: StructureContent; folders: Record<string, string[]> }) {
  const uses = arrowsOf(content)
  return <div className="space-y-3 sm:hidden">
    {content.parts.map(part => <div key={part.name} className="overflow-hidden rounded-xl border border-border bg-card">
      <div className="border-b border-border/70 bg-muted/40 px-3 py-2">
        <p dir="auto" className="text-sm font-semibold">{part.name}</p>
        <p dir="auto" className="text-xs text-muted-foreground">{part.owns}</p>
      </div>
      <ul className="divide-y divide-border/70">{part.layers.map(layer => {
        const key = layerKey(part.name, layer.id)
        const targets = layer.may_use.map(ref => refKey(part.name, ref)).filter(to => uses.some(a => a.from === key && a.to === to))
        return <li key={layer.id} className="px-3 py-2 text-sm">
          <p dir="auto" className="font-medium">{layer.id}</p>
          <p dir="auto" className="text-xs text-muted-foreground">{layer.role}</p>
          {folders[key] && <p className="font-mono text-[11px] text-muted-foreground"><bdi dir="ltr">{folders[key].join(', ')}</bdi></p>}
          <p className="pt-0.5 text-xs"><Rich text="structures.mayUseList" parts={{ bdi: <bdi /> }} values={{ layers: targets.map(t => t.startsWith(`${part.name}/`) ? t.slice(part.name.length + 1) : t.replace('/', ' · ')).join(', ') || tr('structures.nothingElse') }} /></p>
        </li>
      })}</ul>
    </div>)}
  </div>
}
