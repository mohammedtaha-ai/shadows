// The analysis and design period at a glance: how far each area is, what is open, and one
// approval for everything that waits.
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
import { ReadLine } from '../read-line'
import type { Say } from './waiting-item'
import { Flows, Technologies } from './analysis-cards'
import { IdentityBoard } from './identity-board'
import { useOpenPoint } from './open-point-words'
import { useMessages } from '@/i18n'
import { designMessages } from '../design-messages'

type Area = AreaReadiness['area']
type Word = Parameters<Say>[0]
/** How each area is named, drawn and, when its content has a place, where it opens. */
const AREAS: Record<Area, { label: Word; icon: LucideIcon; view?: 'vision' | 'map' | 'decisions'; state?: 'tables' | 'screens'; anchor?: string }> = {
  vision: { label: 'areaVision', icon: Target, view: 'vision' },
  technologies: { label: 'areaTechnologies', icon: Cpu, anchor: 'technologies' },
  flows: { label: 'areaFlows', icon: Route, anchor: 'flows' },
  tables: { label: 'areaTables', icon: Table2, state: 'tables' },
  screens: { label: 'areaScreens', icon: PanelsTopLeft, state: 'screens' },
  identity: { label: 'areaIdentity', icon: Palette, anchor: 'identity' },
  decisions: { label: 'areaDecisions', icon: Gavel, view: 'decisions' },
  map: { label: 'areaMap', icon: Network, view: 'map' },
}
const STATES: Record<AreaReadiness['state'], { label: Word; tone: string; fill: string }> = {
  empty: { label: 'areaEmpty', tone: 'text-faint-foreground', fill: 'bg-border' },
  open: { label: 'areaOpen', tone: 'text-warning', fill: 'bg-warning' },
  agreed: { label: 'areaAgreed', tone: 'text-success', fill: 'bg-success' },
}
/** Open points shown before the rest fold away. */
const POINTS = 4

export function AnalysisView({ projectId }: { projectId: string }) {
  const t = useMessages(designMessages)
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
  if (analysis.isPending) return <SkeletonContent label={t('analysisLoading')} layout="cards" />
  if (analysis.data === undefined) return <ReadLine read={analysis} />
  const data = analysis.data
  const names = (id: string) => data.elements.find(e => e.id === id)?.content.name ?? id
  const refused = approve.data?.filter(outcome => !outcome.approved) ?? []
  const act = { busy: approve.isPending, approve: (items: ApprovalItem[]) => approve.mutate(items) }
  const agreed = data.areas.filter(area => area.state === 'agreed').length
  return (
    <div className="space-y-8">
      <ReadLine read={analysis} />
      <section aria-label={t('analysisReadiness')} className="overflow-hidden rounded-xl border border-border bg-card">
        <div className="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
          <div>
            <p className="text-sm font-semibold">{t('areasAgreed', { agreed, total: data.areas.length })}</p>
            <p className="text-xs text-muted-foreground">{summary(data, t)}</p>
          </div>
          {data.pending.length > 0 && (
            <Button size="lg" disabled={act.busy} onClick={() => act.approve(data.pending.map(p => p.item))}>
              {act.busy ? t('approvingAll') : t('approveAll', { n: data.pending.length })}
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

function summary(data: Analysis, t: Say) {
  const open = data.open === 1 ? t('openPoint') : t('openPoints', { n: data.open })
  const waiting = data.pending.length === 0 ? t('nothingWaitsApproval') : t('waitingApproval', { n: data.pending.length })
  return `${open} · ${waiting}`
}

/** One area of the period: its state, how much of it is approved, and the way to it. */
function AreaStep({ area, projectId }: { area: AreaReadiness; projectId: string }) {
  const t = useMessages(designMessages)
  const { label, icon: Icon, view, state: diagram, anchor } = AREAS[area.area]
  const state = STATES[area.state]
  const share = area.state === 'agreed' ? 1 : area.written === 0 ? 0 : area.approved / area.written
  const body = <>
    <span className="flex items-center gap-2">
      <Icon aria-hidden className={cn('size-4 shrink-0', state.tone)} />
      <span className="truncate text-[13px] font-medium">{t(label)}</span>
    </span>
    <span className="flex items-baseline justify-between gap-2 text-2xs text-muted-foreground">
      <span>{t(state.label)}</span>
      {area.written > 0 && area.area !== 'map' && <span className="tabular-nums" title={t('approvedOfWritten')}>{area.approved}/{area.written}</span>}
    </span>
    <span aria-hidden className="h-1 overflow-hidden rounded-full bg-border">
      <span className={cn('block h-full rounded-full', state.fill)} style={{ width: `${share * 100}%` }} />
    </span>
  </>
  const look = 'flex h-full flex-col gap-1.5 bg-card px-4 py-3 outline-none'
  // The ring is inside: the frame around the areas cuts what stands out of it.
  const press = cn(look, 'transition-colors hover:bg-muted focus-visible:bg-muted focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset')
  return (
    <li>
      {view !== undefined ? <Link to="/projects/$projectId/workspace" params={{ projectId }} search={{ view }} className={press}>{body}</Link>
        : diagram !== undefined ? <Link to="/projects/$projectId/state" params={{ projectId }} search={{ view: diagram }} className={press}>{body}</Link>
          : anchor !== undefined ? <a href={`#${anchor}`} onClick={event => {
            // The page scrolls in its own frame, and the address belongs to the router.
            event.preventDefault()
            const still = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches === true
            document.getElementById(anchor)?.scrollIntoView({ behavior: still ? 'auto' : 'smooth' })
          }} className={press}>{body}</a>
            : <div className={look}>{body}</div>}
    </li>
  )
}

/** Everything that is missing or does not agree, conflicts first. */
function OpenPoints({ areas }: { areas: AreaReadiness[] }) {
  const t = useMessages(designMessages)
  const say = useOpenPoint()
  const points = [
    ...areas.flatMap(area => area.conflicts.map(text => ({ area: area.area, text, conflict: true }))),
    ...areas.flatMap(area => area.missing.map(text => ({ area: area.area, text, conflict: false }))),
  ]
  if (points.length === 0) return null
  const row = ({ area, text, conflict }: typeof points[number]) => (
    <li key={`${area}:${text}`} className="flex items-center gap-3 px-4 py-2.5">
      <TriangleAlert aria-label={conflict ? t('pointConflict') : t('pointMissing')}
        className={cn('size-4 shrink-0', conflict ? 'text-destructive-foreground' : 'text-warning')} />
      <span dir="auto" className="min-w-0 flex-1 text-sm break-words">{say(text)}</span>
      <span className="shrink-0 text-xs text-muted-foreground max-sm:hidden">{t(AREAS[area].label)}</span>
    </li>
  )
  return (
    <Section title={t('stillOpen')} count={points.length}>
      <Rows>{points.slice(0, POINTS).map(row)}</Rows>
      {points.length > POINTS && (
        <details className="group">
          <summary className="cursor-pointer text-xs text-muted-foreground hover:text-foreground group-open:mb-2.5">{t('morePoints', { n: points.length - POINTS })}</summary>
          <Rows>{points.slice(POINTS).map(row)}</Rows>
        </details>
      )}
    </Section>
  )
}
