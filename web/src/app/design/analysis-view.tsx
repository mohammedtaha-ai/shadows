// The analysis and design period at a glance: what each area holds, what is open, and one
// approval for everything that waits.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { useRef } from 'react'
import { attemptFor, type Attempt } from '@/api/command-id'
import {
  analysisQuery, approveMany, designKeys, type Analysis, type AnalysisElement, type ApprovalItem,
  type AreaReadiness,
} from '@/api/design'
import { Button } from '@/components/ui/button'
import { Panel } from '@/components/ui/panel'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useProjectEvents } from '@/stream'
import { ErrorLine } from '../error-line'
import type { Say } from './waiting-item'
import { IdentityBoard } from './identity-board'
import { useMessages } from '@/i18n'
import { designMessages } from '../design-messages'

const AREAS = {
  vision: 'areaVision', technologies: 'areaTechnologies', tables: 'areaTables', flows: 'areaFlows',
  screens: 'areaScreens', identity: 'areaIdentity', decisions: 'areaDecisions', map: 'areaMap',
} as const satisfies Record<AreaReadiness['area'], string>
const STATES = {
  empty: { label: 'areaEmpty', dot: 'border border-muted-foreground' },
  open: { label: 'areaOpen', dot: 'bg-warning' },
  agreed: { label: 'areaAgreed', dot: 'bg-success' },
} as const satisfies Record<AreaReadiness['state'], { label: string; dot: string }>
/** Points shown before the rest fold away. */
const POINTS = 3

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
  if (analysis.isError) return <ErrorLine error={analysis.error} />
  const data = analysis.data
  const names = (id: string) => data.elements.find(e => e.id === id)?.content.name ?? id
  const refused = approve.data?.filter(outcome => !outcome.approved) ?? []
  const act = { busy: approve.isPending, approve: (items: ApprovalItem[]) => approve.mutate(items) }
  return (
    <div className="space-y-8">
      <section aria-labelledby="readiness" className="space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 id="readiness" className="text-base font-semibold">{t('analysisTitle')}</h2>
            <p className="text-sm text-muted-foreground">{summary(data, t)}</p>
          </div>
          {data.pending.length > 0 && (
            <Button disabled={act.busy} onClick={() => act.approve(data.pending.map(p => p.item))}>
              {act.busy ? t('approvingAll') : t('approveAll', { n: data.pending.length })}
            </Button>
          )}
        </div>
        {approve.error && <ErrorLine error={approve.error} />}
        {refused.length > 0 && (
          <ul role="alert" className="text-sm text-destructive-foreground">
            {refused.map(outcome => <li key={JSON.stringify(outcome.item)} dir="auto">{outcome.error}</li>)}
          </ul>
        )}
        <ul className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
          {data.areas.map(area => <AreaCard key={area.area} area={area} projectId={projectId} />)}
        </ul>
      </section>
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

function AreaCard({ area, projectId }: { area: AreaReadiness; projectId: string }) {
  const t = useMessages(designMessages)
  const state = STATES[area.state]
  const points = [...area.conflicts.map(text => ({ text, conflict: true })), ...area.missing.map(text => ({ text, conflict: false }))]
  const view = area.area === 'tables' ? 'tables' : area.area === 'screens' ? 'screens' : undefined
  return (
    <li>
      <Panel size="sm" className="h-full space-y-2">
        <div className="flex items-center justify-between gap-2">
          <h3 className="text-sm font-medium">{t(AREAS[area.area])}</h3>
          <span className="flex items-center gap-1.5 text-xs text-muted-foreground">
            <span aria-hidden className={`size-2 rounded-full ${state.dot}`} />{t(state.label)}
          </span>
        </div>
        {area.written > 0 && area.area !== 'map' && (
          <p className="text-xs text-muted-foreground">
            {t('writtenApproved', { written: area.written, approved: area.approved })}
            {view !== undefined && <> · <Link to="/projects/$projectId/state" params={{ projectId }} search={{ view }}
              className="text-accent-line hover:underline">{t('openDiagram')}</Link></>}
          </p>
        )}
        <Points points={points.slice(0, POINTS)} />
        {points.length > POINTS && (
          <details className="text-xs">
            <summary className="cursor-pointer text-muted-foreground">{t('morePoints', { n: points.length - POINTS })}</summary>
            <Points points={points.slice(POINTS)} />
          </details>
        )}
      </Panel>
    </li>
  )
}

function Points({ points }: { points: { text: string; conflict: boolean }[] }) {
  if (points.length === 0) return null
  return (
    <ul className="space-y-1 text-xs">
      {points.map(({ text, conflict }) => (
        <li key={text} dir="auto" className={conflict ? 'text-destructive-foreground' : 'text-foreground'}>{text}</li>
      ))}
    </ul>
  )
}

interface Act { busy: boolean; approve: (items: ApprovalItem[]) => void }

function ApproveElement({ element, busy, approve }: { element: AnalysisElement } & Act) {
  const t = useMessages(designMessages)
  if (element.approved_at != null) return <span className="text-xs text-muted-foreground">{t('elementApproved')}</span>
  return (
    <Button size="sm" variant="outline" disabled={busy} aria-label={t('approveNamed', { name: element.content.name })}
      onClick={() => approve([{ kind: 'element', id: element.id, revision: element.revision }])}>
      {t('approveElement')}
    </Button>
  )
}

function Technologies({ elements, ...act }: { elements: AnalysisElement[] } & Act) {
  const t = useMessages(designMessages)
  const found = elements.flatMap(element => element.content.kind === 'technology' ? [{ element, tech: element.content }] : [])
  return (
    <section aria-labelledby="technologies" className="space-y-3">
      <h2 id="technologies" className="text-base font-semibold">{t('areaTechnologies')}</h2>
      {found.length === 0 && <Empty>{t('noTechnologies')}</Empty>}
      <ul className="divide-y divide-border">
        {found.map(({ element, tech }) => (
          <li key={element.id} className="grid gap-x-6 gap-y-1 py-3 text-sm sm:grid-cols-[14rem_minmax(0,1fr)_auto]">
            <div>
              <p className="font-medium">
                {tech.link != null && /^https?:\/\//.test(tech.link)
                  ? <a href={tech.link} target="_blank" rel="noreferrer" className="hover:underline">{tech.name}</a>
                  : tech.name}
                {tech.version != null && <span className="font-normal text-muted-foreground"> {tech.version}</span>}
              </p>
              <p className="text-xs text-muted-foreground">{tech.role}{tech.licence != null && ` · ${tech.licence}`}</p>
            </div>
            <div className="max-w-prose space-y-1">
              <p dir="auto">{tech.why || tech.purpose}</p>
              {(tech.alternatives ?? []).map(other => (
                <p key={other.name} dir="auto" className="text-xs text-muted-foreground">
                  {t('insteadOf', { name: other.name, why: other.why_not })}
                </p>
              ))}
            </div>
            <ApproveElement element={element} {...act} />
          </li>
        ))}
      </ul>
    </section>
  )
}

function Flows({ elements, names, ...act }: { elements: AnalysisElement[]; names: (id: string) => string } & Act) {
  const t = useMessages(designMessages)
  const found = elements.flatMap(element => element.content.kind === 'flow' ? [{ element, flow: element.content }] : [])
  const list = (ids: string[] | undefined) => (ids ?? []).map(names).join(', ')
  return (
    <section aria-labelledby="flows" className="space-y-3">
      <h2 id="flows" className="text-base font-semibold">{t('areaFlows')}</h2>
      {found.length === 0 && <Empty>{t('noFlows')}</Empty>}
      <ul className="grid items-start gap-3 lg:grid-cols-2">
        {found.map(({ element, flow }) => (
          <li key={element.id}>
            <Panel size="md" className="space-y-3 text-sm">
              <div className="flex items-start justify-between gap-3">
                <div>
                  <h3 dir="auto" className="font-medium">{flow.name}</h3>
                  <p dir="auto" className="text-xs text-muted-foreground">{flow.actor}: {flow.trigger}</p>
                </div>
                <ApproveElement element={element} {...act} />
              </div>
              <ol className="list-decimal space-y-1 ps-5 marker:text-muted-foreground">
                {flow.steps.map((step, index) => <li key={index} dir="auto">{step}</li>)}
              </ol>
              {(flow.rules ?? []).length > 0 && (
                <Named title={t('flowRules')}>{(flow.rules ?? []).map(rule => <li key={rule} dir="auto">{rule}</li>)}</Named>
              )}
              {(flow.errors ?? []).length > 0 && (
                <Named title={t('flowErrors')}>
                  {(flow.errors ?? []).map(error => <li key={error.when} dir="auto">{error.when}: {error.then}</li>)}
                </Named>
              )}
              <dl className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 gap-y-0.5 text-xs">
                {([['areaScreens', list(flow.screens)], ['flowReads', list(flow.reads)], ['flowWrites', list(flow.writes)], ['flowResult', flow.result ?? '']] as const)
                  .filter(([, text]) => text !== '')
                  .map(([term, text]) => (
                    <div key={term} className="contents">
                      <dt className="text-muted-foreground">{t(term)}</dt><dd dir="auto">{text}</dd>
                    </div>
                  ))}
              </dl>
            </Panel>
          </li>
        ))}
      </ul>
    </section>
  )
}

function Named({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <div>
      <p className="text-xs text-muted-foreground">{title}</p>
      <ul className="list-disc space-y-0.5 ps-5 marker:text-muted-foreground">{children}</ul>
    </div>
  )
}

function Empty({ children }: { children: React.ReactNode }) {
  return <p className="text-sm text-muted-foreground">{children}</p>
}
