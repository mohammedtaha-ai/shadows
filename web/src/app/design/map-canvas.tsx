import '@xyflow/react/dist/style.css'
import { Controls, type Edge, MarkerType, MiniMap, type Node, type NodeChange, Panel, ReactFlow, useReactFlow } from '@xyflow/react'
import { Link } from '@tanstack/react-router'
import { type CSSProperties, useEffect, useMemo, useState } from 'react'
import type { EffectiveStandards, Part } from '@/api/design'
import { Ltr, useMessages } from '@/i18n'
import { designMessages } from '../design-messages'
import { useFlowWords } from '../flow-words'
import { THEME as FLOW_THEME } from '../workflows/flow-theme'

type PartKind = EffectiveStandards['base']['parts'][number]

/** The shared canvas colours, plus the default node's, which this canvas alone uses. */
const THEME = {
  ...FLOW_THEME,
  '--xy-node-background-color': 'var(--card)',
  '--xy-node-color': 'var(--foreground)',
  '--xy-node-border': '1px solid var(--border)',
} as CSSProperties

const WIDTH = 280
const GAP = { x: 30, y: 36 }
/** A card's height before React Flow has measured it. */
const UNMEASURED = 190

const ARROW = { type: MarkerType.ArrowClosed, width: 14, height: 14, color: 'var(--faint-foreground)' }
const DASH = '6 5'

/** One permission between two shown parts: which of the user's layers may use which of the target's. */
type Allowed = { from: Part; to: Part; layers: string[] }

/**
 * The visible ownership scope. Data and pagination belong to its caller. `allowed` is the
 * standards' part catalog when the caller shows the permission overlay, and undefined otherwise.
 */
export function MapCanvas({parts,projectId,selected,allowed}: {
  parts:Part[];projectId:string;selected?:string;allowed?:PartKind[]
}) {
  const t = useMessages(designMessages)
  const permissions = useMemo(() => allowed ? permitted(parts,allowed) : [],[parts,allowed])
  // Cards grow with their layers, so each row starts below the tallest card above it. The
  // measured sizes also go back on the nodes: the minimap draws only nodes with a size.
  const [heights,setHeights] = useState<Record<string,number>>({})
  const onNodesChange = (changes: NodeChange[]) => {
    const measured = changes.flatMap(c => c.type === 'dimensions' && c.dimensions ? [[c.id,c.dimensions.height] as const] : [])
    if (measured.length > 0) setHeights(old => measured.every(([id,h]) => old[id] === h) ? old : {...old,...Object.fromEntries(measured)})
  }
  const nodes = useMemo<Node[]>(() => {
    // Persistence sits on the bottom rank; edge meaning never depends on position.
    const shown = [...parts].sort((a,b) => Number(a.content.kind === 'database') - Number(b.content.kind === 'database'))
    const height = (part: Part) => heights[part.id] ?? UNMEASURED
    const rows: number[] = []
    for (let row = 0, y = 0; row * 2 < shown.length; row++) {
      rows.push(y)
      y += Math.max(...shown.slice(row * 2, row * 2 + 2).map(height)) + GAP.y
    }
    return shown.map((part,index) => ({id:part.id,
      position:{x:(index % 2)*(WIDTH + GAP.x),y:rows[Math.floor(index/2)]},
      ...(heights[part.id] === undefined ? {} : {measured:{width:WIDTH,height:heights[part.id]}}),
      selected:part.id === selected,
      style:{width:WIDTH,borderRadius:16,padding:0,textAlign:'start'},
      data:{label:<article data-map-part={part.id} className="space-y-2 p-4 text-sm">
        <Link to="/projects/$projectId/workspace" params={{projectId}} search={{view:'map',part:part.id}}
          className="nodrag font-semibold text-accent-line hover:underline" dir="auto">{part.content.title}</Link>
        <p className="text-xs text-muted-foreground">{part.content.kind || t('noKind')}</p>
        <p className="break-all font-mono text-xs">{part.content.folder ? <Ltr>{part.content.folder}</Ltr> : t('noFolder')}</p>
        <p className="text-xs">{t('serves', { items: (part.content.serves ?? []).join(', ') || t('noLinkedItems') })}</p>
        <ul aria-label={t('layersOf', { title: part.content.title })} className="space-y-1 text-xs">{part.content.layers?.map(layer => <li key={layer.layer}>
          <span className="font-medium">{layer.layer}</span> · <span className="break-all text-muted-foreground">
            {layer.not_used != null ? t('notUsedReason', { reason: layer.not_used }) : layer.place}
          </span>
        </li>)}</ul>
      </article>},
    }))
  },[parts,projectId,selected,heights,t])
  const laidOut = parts.every(part => heights[part.id] !== undefined)
  const edges = useMemo<Edge[]>(() => permissions.map(({from,to}) => ({
    id:`allowed:${from.id}:${to.id}`, source:from.id, target:to.id, focusable:false,
    style:{stroke:'var(--muted-foreground)',strokeDasharray:DASH}, markerEnd:ARROW,
  })),[permissions])
  const flow = useFlowWords()
  const boxes = useMemo(() => flow.boxes(nodes),[flow,nodes])
  const lines = useMemo(() => flow.lines(edges),[flow,edges])
  return <section aria-label={t('mapCanvas')} data-project-map className="space-y-3">
    <div className="hidden h-[32rem] min-w-0 overflow-hidden rounded-xl border border-border bg-card/40 sm:block">
      <ReactFlow nodes={boxes} edges={lines} onNodesChange={onNodesChange} nodesDraggable={false} nodesConnectable={false}
        ariaLabelConfig={flow.controls} edgesFocusable={false} colorMode="dark" fitView fitViewOptions={FIT} minZoom={0.15}
        style={THEME}>
        <FitOnLayout ready={laidOut} />
        <Controls showInteractive={false} />
        {parts.length > 8 && <MiniMap pannable zoomable />}
        {allowed && <Panel position="top-right"><Legend text={t('legend')} /></Panel>}
      </ReactFlow>
    </div>
    <p className="text-xs text-muted-foreground">{t('dependenciesNotRecorded')}</p>
    {allowed && <section aria-label={t('allowedDependencies')} className="space-y-1 text-xs">
      <Legend text={t('legend')} />
      {permissions.length === 0 ? <p>{t('noAllowedDependencies')}</p>
        : <ul className="space-y-1">{permissions.map(({from,to,layers}) => <li key={`${from.id}:${to.id}`} dir="auto">
          {t('mayUse', { from: from.content.title, to: to.content.title })}: <Ltr>{layers.join(', ')}</Ltr>
        </li>)}</ul>}
    </section>}
    <nav aria-label={t('mapPartsList')}>
      <ul className="divide-y divide-border/70 overflow-hidden rounded-xl border border-border bg-card">{parts.map(part => <li key={part.id} className="flex flex-wrap items-center gap-x-3 gap-y-1 px-4 py-2.5 text-sm">
        <Link to="/projects/$projectId/workspace" params={{projectId}} search={{view:'map',part:part.id}}
          aria-current={part.id === selected ? 'page' : undefined}
          className="font-medium hover:underline aria-[current=page]:text-accent-line" dir="auto">{part.content.title}</Link>
        <span className="rounded-md bg-muted px-1.5 py-0.5 text-2xs text-muted-foreground">{part.content.kind || t('noKind')}</span>
        <span className="ms-auto break-all font-mono text-xs text-muted-foreground">{part.content.folder ? <Ltr>{part.content.folder}</Ltr> : t('noFolder')}</span>
      </li>)}</ul>
    </nav>
  </section>
}

const FIT = {padding:0.2,maxZoom:1}

/** The first fit runs before the cards are measured; fit again once they are laid out. */
function FitOnLayout({ready}: {ready:boolean}) {
  const flow = useReactFlow()
  useEffect(() => { if (ready) void flow.fitView(FIT) },[ready,flow])
  return null
}

function Legend({ text }: { text: string }) {
  return <div data-map-legend className="flex items-center gap-1.5 rounded-md border border-border bg-background/90 px-2 py-1 text-[11px] text-muted-foreground">
    <svg width="22" height="6" aria-hidden>
      <line x1="0" y1="3" x2="22" y2="3" stroke="var(--muted-foreground)" strokeWidth="1.5" strokeDasharray={DASH} />
    </svg>
    {text}
  </div>
}

/** The catalog's cross-part `may_use` between the shown parts' used layers, one entry per part pair. */
function permitted(parts: Part[], kinds: PartKind[]): Allowed[] {
  const used = (part: Part) => (part.content.layers ?? []).filter(layer => layer.not_used == null).map(layer => layer.layer)
  const out: Allowed[] = []
  for (const from of parts) {
    const kind = kinds.find(k => k.name === from.content.kind?.trim())
    for (const to of parts) {
      if (to.id === from.id) continue
      const layers = used(from).flatMap(id => (kind?.layers.find(spec => spec.id === id)?.may_use ?? [])
        .filter(ref => ref.part_kind != null && ref.part_kind === to.content.kind?.trim() && used(to).includes(ref.layer))
        .map(ref => `${id} → ${ref.part_kind}.${ref.layer}`))
      if (layers.length > 0) out.push({from,to,layers})
    }
  }
  return out
}
