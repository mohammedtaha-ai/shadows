// One job: draw laid-out tables or screens on a React Flow canvas, with a list below that is always shown.
import '@xyflow/react/dist/style.css'
import { BaseEdge, Controls, EdgeLabelRenderer, type EdgeProps, Handle, MarkerType, MiniMap, type NodeMouseHandler, type NodeProps, Position, ReactFlow } from '@xyflow/react'
import { useMemo } from 'react'
import { useFlowWords } from '@/app/flow-words'
import { THEME } from '@/app/workflows/flow-theme'
import { useMessages } from '@/i18n'
import { projectStateMessages } from './messages'
import { StateBadge } from './state-badge'
import { type DiagramEdge, EDGE_LABEL, type ElementNode, NODE_LINES } from './diagram-layout'

const ARROW = { type: MarkerType.ArrowClosed, width: 14, height: 14, color: 'var(--muted-foreground)' }
const line = (height: number) => ({ height, lineHeight: `${height}px` })

// Every line is drawn at the height diagram-layout counted for it, so the laid-out box holds them all.
function ElementNodeView({ data }: NodeProps<ElementNode>) {
  const t = useMessages(projectStateMessages)
  const { element, state } = data.view
  return (
    <article data-element={element.id} data-element-kind={element.content.kind}
      className="box-border h-full w-full overflow-hidden rounded-xl border border-border bg-card px-3 py-2 text-start shadow-sm">
      <p dir="auto" className="truncate text-sm font-medium" style={line(NODE_LINES.name)}>{element.content.name}</p>
      <p className="truncate text-[11px] text-faint-foreground" style={line(NODE_LINES.meta)}>{t('asPlanned', { id: element.id, revision: element.revision })}</p>
      <div className="flex items-center" style={{ height: NODE_LINES.badge }}><StateBadge state={state.state} /></div>
      {state.behind && state.built_revision !== null && (
        <p className="truncate text-[11px] text-muted-foreground" style={line(NODE_LINES.behind)}>{t('builtNewer', { revision: state.built_revision })}</p>
      )}
      <ul style={{ marginTop: NODE_LINES.gap }}>
        {data.rows.map((row, index) => (
          <li key={index} dir="auto" title={row} className="truncate text-[11px] text-muted-foreground" style={line(NODE_LINES.row)}>{row}</li>
        ))}
      </ul>
      <Handle type="target" position={Position.Left} isConnectable={false} className="opacity-0" />
      <Handle type="source" position={Position.Right} isConnectable={false} className="opacity-0" />
    </article>
  )
}

// Draws the path diagram-layout computed through dagre's label slot, so links both ways between
// two nodes stay apart; the label is HTML so the `when` text reads in its own direction.
function DiagramEdgeView({ id, data, markerEnd }: EdgeProps<DiagramEdge>) {
  if (data === undefined) return null
  return (
    <>
      <BaseEdge id={id} path={data.path} markerEnd={markerEnd} style={{ stroke: 'var(--muted-foreground)', strokeWidth: 1.5 }} />
      <EdgeLabelRenderer>
        <div data-link={id} dir="auto" title={data.label}
          className="nodrag nopan pointer-events-auto absolute line-clamp-2 overflow-hidden rounded-md border border-border bg-background px-1.5 py-0.5 text-center text-[10px] leading-[14px] text-muted-foreground"
          style={{
            maxWidth: EDGE_LABEL.width, maxHeight: EDGE_LABEL.height,
            transform: `translate(-50%, -50%) translate(${data.labelX}px, ${data.labelY}px)`,
          }}>
          {data.label}
        </div>
      </EdgeLabelRenderer>
    </>
  )
}

const nodeTypes = { element: ElementNodeView }
const edgeTypes = { diagram: DiagramEdgeView }

export function ElementCanvas({ label, nodes, edges, selected, onOpen }: {
  /** The section's aria-label: "ER diagram" or "Screen flow". */
  label: string
  nodes: ElementNode[]
  edges: DiagramEdge[]
  /** The open element's id, drawn selected. */
  selected?: string
  /** Called from onNodeClick. */
  onOpen: (elementId: string) => void
}) {
  const flow = useFlowWords()
  const shownNodes = useMemo(() => flow.boxes(nodes.map(item => ({ ...item, selected: item.id === selected }))), [flow, nodes, selected])
  const shownEdges = useMemo(() => flow.lines(edges.map(edge => ({ ...edge, focusable: false, markerEnd: ARROW }))), [flow, edges])
  const onNodeClick: NodeMouseHandler = (_event, item) => onOpen(item.id)
  return (
    <section aria-label={label} className="space-y-3">
      <div className="hidden h-[32rem] min-w-0 overflow-hidden rounded-xl border border-border bg-card/40 sm:block">
        <ReactFlow nodes={shownNodes} edges={shownEdges} ariaLabelConfig={flow.controls} nodeTypes={nodeTypes} edgeTypes={edgeTypes} onNodeClick={onNodeClick}
          nodesDraggable={false} nodesConnectable={false} edgesFocusable={false} colorMode="dark" fitView
          fitViewOptions={{ padding: 0.2, maxZoom: 1 }} minZoom={0.15} style={THEME}>
          <Controls showInteractive={false} />
          {/* A small diagram is all in view; the map would only cover it. */}
          {nodes.length > 8 && <MiniMap pannable zoomable />}
        </ReactFlow>
      </div>
    </section>
  )
}
