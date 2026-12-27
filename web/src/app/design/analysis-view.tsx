// The analysis and design period at a glance: how far each area is, what is open, and one
// approval for everything that waits.
import { tr } from '@/i18n'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { cn } from 'cn'
import { Cpu, Gavel, type LucideIcon, Network, Palette, PanelsTopLeft, Route, Table2, Target, TriangleAlert } from 'lucide-react'
import { useRef } from 'react'
import { attemptFor, type Attempt } from '@/api/command-id'
import {
  analysisQuery, approveMany, designKeys, type Analysis, type ApprovalItem, type AreaReadiness,
} from '@/api/design'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useProjectEvents } from '@/stream'
import { Rows, Section } from '../home/section'
import { ErrorLine } from '../error-line'
import { Flows, Technologies } from './analysis-cards'
import { IdentityBoard } from './identity-board'

type Area = AreaReadiness['area']
/** How each area is named, drawn and, when its content has a place, where it opens. */
const AREAS: Record<Area, { label: string; icon: LucideIcon; view?: 'vision' | 'decisions'; galaxy?: true; state?: 'tables' | 'screens'; anchor?: string }> = {
  vision: { label: tr('design.vision'), icon: Target, view: 'vision' },
  technologies: { label: tr('design.technologies'), icon: Cpu, anchor: 'technologies' },
  flows: { label: tr('design.businessFlows'), icon: Route, anchor: 'flows' },
  tables: { label: tr('design.tables'), icon: Table2, state: 'tables' },
  screens: { label: tr('design.screens'), icon: PanelsTopLeft, state: 'screens' },
  identity: { label: tr('design.identity'), icon: Palette, anchor: 'identity' },
  decisions: { label: tr('design.decisions'), icon: Gavel, view: 'decisions' },
  map: { label: tr('design.parts'), icon: Network, galaxy: true },
}
const STATES: Record<AreaReadiness['state'], { label: string; tone: string; fill: string }> = {
  empty: { label: tr('design.notStarted'), tone: 'text-faint-foreground', fill: 'bg-border' },
  open: { label: tr('design.inProgress'), tone: 'text-warning', fill: 'bg-warning' },
  agreed: { label: tr('design.agreed'), tone: 'text-success', fill: 'bg-success' },
}
/** Open points shown before the rest fold away. */
const POINTS = 4

export function AnalysisView({ projectId }: { projectId: string }) {
  useProjectEvents(projectId)
  const client = useQueryClient()
  const analysis = useQuery(analysisQuery(projectId))
  const attempt = useRef<Attempt | null>(null)
  const approve = useMutation({
    mutationFn: (items: ApprovalItem[]) => {
      attempt.current = attemptFor(attempt.current, { projectId, items: JSON.stringify(items) })
      return approveMany(projectId, items, attempt.current.commandId)
    },
    onSuccess: () => { attempt.current = null },
    onSettled: () => client.invalidateQueries({ queryKey: designKeys.all(projectId) }),
  })
  if (analysis.isPending) return <SkeletonContent label={tr('design.loadingTheAnalysis')} layout="cards" />
  if (analysis.isError) return <ErrorLine error={analysis.error} />
  const data = analysis.data
  const names = (id: string) => data.elements.find(e => e.id === id)?.content.name ?? id
  const refused = approve.data?.filter(outcome => !outcome.approved) ?? []
  const act = { busy: approve.isPending, approve: (items: ApprovalItem[]) => approve.mutate(items) }
  const agreed = data.areas.filter(area => area.state === 'agreed').length
  return (
    <div className="space-y-8">
      <section aria-label={tr('design.readiness')} className="overflow-hidden rounded-xl border border-border bg-card">
        <div className="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
          <div>
            <p className="text-sm font-semibold">{tr('design.ofAreasAgreed', { agreed, count: data.areas.length })}</p>
            <p className="text-xs text-muted-foreground">{summary(data)}</p>
          </div>
          {data.pending.length > 0 && (
            <Button size="lg" disabled={act.busy} onClick={() => act.approve(data.pending.map(p => p.item))}>
              {act.busy ? tr('design.approving') : tr('design.approveAll', { count: data.pending.length })}
            </Button>
          )}
        </div>
        {(approve.error !== null || refused.length > 0) && (
          <div className="space-y-1 border-t border-border px-4 py-3">
            {approve.error && <ErrorLine error={approve.error} />}
            {refused.length > 0 && (
              <ul role="alert" className="text-sm text-destructive-foreground">
                {refused.map(outcome => <li key={JSON.stringify(outcome.item)} dir="auto">{outcome.error}</li>)}
              </ul>
            )}
          </div>
        )}
        <ul className="grid grid-cols-2 gap-px border-t border-border bg-border/70 sm:grid-cols-4">
          {data.areas.map(area => <AreaStep key={area.area} area={area} projectId={projectId} />)}
        </ul>
      </section>
      <OpenPoints areas={data.areas} />
      <IdentityBoard view={data.identity} busy={act.busy}
        onApprove={version => act.approve([{ kind: 'identity', version }])} />
      <Technologies elements={data.elements} {...act} />
      <Flows elements={data.elements} names={names} {...act} />
    </div>
  )
}

function summary(data: Analysis) {
  const open = tr('design.openPoints', { count: data.open })
  const waiting = data.pending.length === 0 ? tr('design.nothingWaits') : tr('design.waitingForYourApproval', { count: data.pending.length })
  return `${open} · ${waiting}`
}

/** One area of the period: its state, how much of it is approved, and the way to it. */
function AreaStep({ area, projectId }: { area: AreaReadiness; projectId: string }) {
  const { label, icon: Icon, view, galaxy, state: diagram, anchor } = AREAS[area.area]
  const state = STATES[area.state]
  const share = area.state === 'agreed' ? 1 : area.written === 0 ? 0 : area.approved / area.written
  const body = <>
    <span className="flex items-center gap-2">
      <Icon aria-hidden className={cn('size-4 shrink-0', state.tone)} />
      <span className="truncate text-[13px] font-medium">{label}</span>
    </span>
    <span className="flex items-baseline justify-between gap-2 text-2xs text-muted-foreground">
      <span>{state.label}</span>
      {area.written > 0 && area.area !== 'map' && <span className="tabular-nums" title={tr('design.approvedOfWritten')}>{area.approved}/{area.written}</span>}
    </span>
    <span aria-hidden className="h-1 overflow-hidden rounded-full bg-border">
      <span className={cn('block h-full rounded-full', state.fill)} style={{ width: `${share * 100}%` }} />
    </span>
  </>
  const look = 'flex h-full flex-col gap-1.5 bg-card px-4 py-3 outline-none'
  const press = cn(look, 'transition-colors hover:bg-muted focus-visible:bg-muted')
  return (
    <li>
      {galaxy ? <Link to="/projects/$projectId/galaxy" params={{ projectId }} className={press}>{body}</Link>
        : view !== undefined ? <Link to="/projects/$projectId/workspace" params={{ projectId }} search={{ view }} className={press}>{body}</Link>
        : diagram !== undefined ? <Link to="/projects/$projectId/state" params={{ projectId }} search={{ view: diagram }} className={press}>{body}</Link>
          : anchor !== undefined ? <a href={`#${anchor}`} onClick={event => {
            // The page scrolls in its own frame, and the address belongs to the router.
            event.preventDefault()
            document.getElementById(anchor)?.scrollIntoView({ behavior: 'smooth' })
          }} className={press}>{body}</a>
            : <div className={look}>{body}</div>}
    </li>
  )
}

/** Everything that is missing or does not agree, conflicts first. */
function OpenPoints({ areas }: { areas: AreaReadiness[] }) {
  const points = [
    ...areas.flatMap(area => area.conflicts.map(text => ({ area: area.area, text, conflict: true }))),
    ...areas.flatMap(area => area.missing.map(text => ({ area: area.area, text, conflict: false }))),
  ]
  if (points.length === 0) return null
  const row = ({ area, text, conflict }: typeof points[number]) => (
    <li key={`${area}:${text}`} className="flex items-center gap-3 px-4 py-2.5">
      <TriangleAlert aria-label={conflict ? tr('design.conflict') : tr('design.missing')}
        className={cn('size-4 shrink-0', conflict ? 'text-destructive-foreground' : 'text-warning')} />
      <span dir="auto" className="min-w-0 flex-1 text-sm break-words">{text}</span>
      <span className="shrink-0 text-xs text-muted-foreground max-sm:hidden">{AREAS[area].label}</span>
    </li>
  )
  return (
    <Section title={tr('design.stillOpen')} count={points.length}>
      <Rows>{points.slice(0, POINTS).map(row)}</Rows>
      {points.length > POINTS && (
        <details className="group">
          <summary className="cursor-pointer text-xs text-muted-foreground hover:text-foreground group-open:mb-2.5">{tr('design.more', { count: points.length - POINTS })}</summary>
          <Rows>{points.slice(POINTS).map(row)}</Rows>
        </details>
      )}
    </Section>
  )
}
