// One job: the face of each card of a drawing.
import { type TextKey, tr } from '@/i18n'
import { cn } from 'cn'
import { Boxes, Flag, KeyRound, Link2, ListTodo, PanelsTopLeft, Table2 } from 'lucide-react'
import type { GalaxyNode } from '@/api/galaxy'
import { MockupThumb } from '../../mockup-browser'
import { kindLabel, stateLabel } from '../model'
import { StateDot } from '../state-dot'
import { SIZE, type Card } from './place'
import { useDrawn } from './drawn'
import { Press } from './press'
import type { PlanWork } from './scope'

const PANEL = 'rounded-xl border border-border bg-card shadow-sm'

export function CardFace({ card }: { card: Card }) {
  const drawn = useDrawn()
  switch (card.type) {
    case 'header': return (
      <Press node={card.node} className="flex h-full w-full flex-col justify-center gap-2 rounded-2xl border border-accent-line/40 bg-card px-4 shadow-sm">
        <span className="flex w-full items-baseline gap-2">
          <bdi className="min-w-0 truncate text-xl font-semibold text-foreground">{card.node.title}</bdi>
          {card.kind && <span className="shrink-0 rounded-md bg-muted px-1.5 py-0.5 text-2xs text-muted-foreground">{card.kind}</span>}
        </span>
        <span dir="auto" className="line-clamp-2 text-[13px] leading-snug text-muted-foreground">{card.about || tr('galaxy.noResponsibilityWrittenYet')}</span>
        <Standing node={card.node} />
      </Press>
    )
    case 'title': return (
      <h2 className="flex h-full items-end gap-2 border-b border-border/60 pb-1 text-sm font-semibold text-foreground">
        {card.text}{card.count && <span className="text-xs font-normal text-faint-foreground">{card.count}</span>}
      </h2>
    )
    case 'layer': return (
      <div onPointerEnter={() => drawn.hover(`layer:${card.layer.id}`)} onPointerLeave={() => drawn.hover(null)}
        className={cn(PANEL, 'pointer-events-auto flex h-full flex-col justify-center px-3', card.layer.unused !== null && 'opacity-60')}>
        <p className="flex min-w-0 items-baseline gap-2">
          <span className="shrink-0 text-sm font-semibold text-foreground">{card.layer.id.replaceAll('_', ' ')}</span>
          <span className="min-w-0 truncate text-xs text-faint-foreground max-sm:hidden" title={card.layer.role}>{card.layer.role}</span>
        </p>
        <p dir="ltr" className="truncate font-mono text-[11px] text-muted-foreground" title={card.layer.folder}>
          {card.layer.unused !== null ? tr('galaxy.notUsed2', { unused: card.layer.unused }) : card.layer.folder || tr('galaxy.noFolderYet')}
        </p>
      </div>
    )
    case 'table': {
      const { node, columns } = card.table
      const shown = columns.slice(0, columns.length > SIZE.rows ? SIZE.rows - 1 : SIZE.rows)
      return (
        <Press node={node} className={cn(PANEL, 'block h-full w-full overflow-hidden')}>
          <Head node={node} icon={Table2} />
          {shown.map(column => (
            <span key={column.name} style={{ height: SIZE.row }} dir="ltr" className="flex items-center gap-1.5 px-3 font-mono text-[11px]">
              {column.key ? <KeyRound aria-label={tr('galaxy.key')} className="size-3 shrink-0 text-warning" />
                : column.refs ? <Link2 aria-label={tr('galaxy.reference')} className="size-3 shrink-0 text-accent-line" /> : <span className="w-3 shrink-0" />}
              <span className="min-w-0 flex-1 truncate text-foreground">{column.name}</span>
              <span className="shrink-0 text-faint-foreground">{column.type}</span>
            </span>
          ))}
          {columns.length > shown.length && <span style={{ height: SIZE.row }} className="flex items-center px-3 text-2xs text-faint-foreground">{tr('galaxy.andMore', { count: columns.length - shown.length })}</span>}
        </Press>
      )
    }
    case 'screen': {
      const { node, elementId, route } = card.screen
      return (
        <Press node={node} className={cn(PANEL, 'flex h-full w-full flex-col overflow-hidden')}>
          <span className="relative block h-[132px] shrink-0 overflow-hidden border-b border-border bg-muted/50">
            <MockupThumb projectId={drawn.projectId} screenId={elementId} name={node.title} width={card.width} />
          </span>
          <span className="flex min-w-0 flex-1 flex-col justify-center px-3">
            <span className="flex items-center gap-2"><StateDot state={node.state} /><bdi className="truncate text-[13px] font-medium">{node.title}</bdi></span>
            <span dir="ltr" className="truncate font-mono text-[11px] text-faint-foreground">{route ?? ' '}</span>
          </span>
        </Press>
      )
    }
    case 'feature': {
      const { node, plans } = card.feature
      return (
        <div className={cn(PANEL, 'flex h-full flex-col overflow-hidden')}>
          <Press node={node} className="flex shrink-0 items-start gap-2 rounded-t-xl px-3 pt-2.5 pb-1.5" >
            <Flag aria-hidden className="mt-0.5 size-3.5 shrink-0 text-accent-line" />
            <span className="line-clamp-2 h-9 min-w-0 flex-1 text-[13px] leading-[18px] font-semibold" dir="auto">{node.title}</span>
            <StateDot state={node.state} />
          </Press>
          <Plans plans={plans} />
        </div>
      )
    }
    case 'plans': return (
      <div className={cn(PANEL, 'flex h-full flex-col overflow-hidden border-dashed')}>
        <p className="h-9 shrink-0 px-3 pt-2.5 text-[13px] font-semibold text-muted-foreground">{card.title}</p>
        <Plans plans={card.plans} />
      </div>
    )
    case 'list': return (
      <ul className={cn(PANEL, 'h-full overflow-y-auto p-2 nowheel')}>
        {card.nodes.map(node => <li key={node.id}><Row node={node} words={kindLabel(node.kind)} /></li>)}
      </ul>
    )
    case 'box': {
      const { node, kind, about, inside, counts } = card.box
      return (
        <div className={cn('flex h-full flex-col rounded-2xl border border-accent-line/35 bg-card shadow-sm', drawn.faded(node) && 'opacity-40')}>
          <Press node={node} className="flex flex-1 flex-col gap-1.5 rounded-2xl p-3.5">
            <span className="flex w-full items-center gap-2">
              <Boxes aria-hidden className="size-4 shrink-0 text-accent-line" />
              <bdi className="min-w-0 flex-1 truncate text-[15px] font-semibold">{node.title}</bdi>
              {kind && <span className="shrink-0 rounded-md bg-muted px-1.5 py-0.5 text-2xs text-muted-foreground">{kind}</span>}
            </span>
            <span dir="auto" className="line-clamp-3 h-[51px] text-xs leading-[17px] text-muted-foreground">{about}</span>
            <span className="flex gap-3 text-2xs text-faint-foreground">
              <Count icon={Flag} n={counts.features} text="galaxy.features" />
              <Count icon={PanelsTopLeft} n={counts.screens} text="galaxy.screenCount" />
              <Count icon={Table2} n={counts.tables} text="galaxy.tableCount" />
            </span>
            <span className="mt-auto block w-full"><Standing node={node} /></span>
          </Press>
          {inside.length > 0 && (
            <div className="flex flex-wrap gap-1.5 px-3.5 pb-3">
              {inside.map(part => (
                <Press key={part.id} node={part} className="flex h-6 w-[122px] items-center gap-1.5 rounded-lg border border-border bg-muted/50 px-2 text-2xs">
                  <StateDot state={part.state} /><bdi className="min-w-0 truncate">{part.title}</bdi>
                </Press>
              ))}
            </div>
          )}
        </div>
      )
    }
    case 'link': return <Row node={card.node} words={card.words} framed />
  }
}

function Row({ node, words, framed }: { node: GalaxyNode; words: string; framed?: boolean }) {
  return (
    <Press node={node} className={cn('flex h-full w-full items-center gap-2 rounded-lg px-3', framed ? 'border border-border bg-card shadow-sm' : 'py-1.5 hover:bg-accent-line/10')}>
      <StateDot state={node.state} />
      <span className="min-w-0 flex-1">
        <bdi className="block truncate text-[13px]">{node.title}</bdi>
        {framed && words && <span className="block truncate text-2xs text-faint-foreground">{words}</span>}
      </span>
      {!framed && <span className="shrink-0 text-2xs text-faint-foreground">{words}</span>}
    </Press>
  )
}

function Head({ node, icon: Icon }: { node: GalaxyNode; icon: typeof Table2 }) {
  return (
    <span style={{ height: SIZE.tableHead }} className="flex items-center gap-2 border-b border-border px-3">
      <Icon aria-hidden className="size-3.5 shrink-0 text-accent-line" />
      <bdi className="min-w-0 flex-1 truncate text-[13px] font-semibold">{node.title}</bdi>
      <StateDot state={node.state} />
    </span>
  )
}

/** A plan's name, then one small square for each of its tasks. */
function Plans({ plans }: { plans: PlanWork[] }) {
  return (
    <div className="min-h-0 flex-1 px-3">
      {plans.map(({ node, tasks }) => (
        <div key={node.id} className="pb-1">
          <Press node={node} className="flex w-full items-center gap-2 rounded-md text-xs" label={tr('galaxy.plan', { node: node.title, state: stateLabel(node.state) })}>
            <span style={{ height: SIZE.plan }} className="flex min-w-0 flex-1 items-center gap-2">
              <ListTodo aria-hidden className="size-3 shrink-0 text-faint-foreground" />
              <bdi className="min-w-0 flex-1 truncate text-muted-foreground">{node.title}</bdi>
              <span className="shrink-0 text-2xs text-faint-foreground tabular-nums">
                {node.progress ? `${node.progress.done}/${node.progress.total}` : stateLabel(node.state)}
              </span>
            </span>
          </Press>
          <div className="flex flex-wrap">
            {tasks.map(task => <TaskSquare key={task.id} task={task} />)}
          </div>
        </div>
      ))}
    </div>
  )
}

const SQUARE: Record<GalaxyNode['state'], string> = {
  done: 'border-success/50 bg-success/20 text-success', running: 'border-accent-line bg-accent-line/25 text-foreground',
  waiting: 'border-warning/60 bg-warning/15 text-warning', gap: 'border-destructive bg-destructive/20 text-destructive-foreground',
  ready: 'border-accent-line/60 text-foreground', approved: 'border-border text-foreground',
  draft: 'border-dashed border-border text-muted-foreground', idea: 'border-dashed border-border text-muted-foreground',
}

function TaskSquare({ task }: { task: GalaxyNode }) {
  return (
    <span style={{ width: SIZE.task, height: SIZE.task }} className="grid place-items-center" title={`${task.title} · ${stateLabel(task.state)}`}>
      <Press node={task} className={cn('grid size-6 place-items-center rounded-md border text-[11px] tabular-nums', SQUARE[task.state])}>
        {task.ref.task}
      </Press>
    </span>
  )
}

function Standing({ node }: { node: GalaxyNode }) {
  const progress = node.progress && node.progress.total > 0 ? node.progress : null
  return (
    <span className="flex w-full items-center gap-2 text-2xs text-muted-foreground">
      <StateDot state={node.state} />{stateLabel(node.state)}
      {progress && (
        <>
          <span className="h-1.5 max-w-48 flex-1 overflow-hidden rounded-full bg-accent-line/15">
            <span className="block h-full rounded-full bg-success" style={{ width: `${(progress.done / progress.total) * 100}%` }} />
          </span>
          <span className="tabular-nums">{tr('galaxy.ofTasks', { done: progress.done, total: progress.total })}</span>
        </>
      )}
    </span>
  )
}

function Count({ icon: Icon, n, text }: { icon: typeof Table2; n: number; text: TextKey }) {
  if (n === 0) return null
  return <span className="inline-flex items-center gap-1"><Icon aria-hidden className="size-3" />{tr(text, { count: n })}</span>
}
