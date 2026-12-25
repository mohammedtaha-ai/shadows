import { taskLabel } from '@/api/task-label'
import { SkeletonContent } from '@/components/ui/skeleton'
// Bounded navigation through a project's primary containment tree.
import { Link } from '@tanstack/react-router'
import { useQuery, type UseQueryResult } from '@tanstack/react-query'
import { projectStateQuery, type ProjectStateView } from '@/api/project-state'
import { Ltr, useMessages } from '@/i18n'
import { designMessages } from '../design-messages'
import { taskState } from '../task-state'
import { TaskStateMark } from '../task-state-mark'
import { accessText } from './status-text'
import { useState } from 'react'
import { type Part } from '@/api/design'
import { partQuery, stageQuery, mapProposalsQuery, standardsQuery } from '@/api/design'
import { threadsQuery } from '@/api/threads'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../error-line'
import { ReadLine } from '../read-line'
import { useSettingNames } from '../setting-names'
import { useOpenPoint } from './open-point-words'
import { WaitingLink } from './waiting-link'
import { PartEditor } from './part-editor'
import { usePartPages } from '@/api/design'
import { MapPartDetails } from './map-part-details'
import { MapCanvas } from './map-canvas'
import { ChevronRight, CornerDownRight, Plus } from 'lucide-react'
import { cn } from 'cn'
import { Nothing, Section } from '../home/section'

export function PartsView({ projectId, selected }: { projectId: string; selected?: string }) {
  const t = useMessages(designMessages)
  const names = useSettingNames()
  const say = useOpenPoint()
  const [destination, setDestination] = useState<Part | null>(null)
  const [creating, setCreating] = useState(false)
  const [canvas, setCanvas] = useState(true)
  const roots = usePartPages(projectId)
  const stage = useQuery(stageQuery(projectId))
  const proposals = useQuery(mapProposalsQuery(projectId))
  const threads = useQuery(threadsQuery(projectId))
  const approved = (stage.data?.map_revision ?? 0) > 0 || proposals.data?.some(p => p.action === 'first' && p.status === 'Approved')
  const pending = proposals.data?.filter(p => p.thread_id !== null && p.status === 'Pending' && !p.outdated) ?? []
  const counts = new Map<string,number>()
  for (const p of pending) if (p.thread_id !== null) counts.set(p.thread_id,(counts.get(p.thread_id) ?? 0)+1)
  const detail = useQuery({ ...partQuery(projectId, selected ?? ''), enabled: selected !== undefined })
  const tasks = useQuery({ ...projectStateQuery(projectId, selected), enabled: selected !== undefined })
  const side = selected !== undefined || (creating && approved === true)
  return <div className={cn('grid min-w-0 gap-6', side && 'xl:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]')}>
    <section className="min-w-0 space-y-3" aria-label={t('projectParts')}>
      {!approved && !stage.isPending && !proposals.isPending && stage.error === null && proposals.error === null &&
        <Nothing>{t('firstMapHelp')}</Nothing>}
      {pending.length > 0 && <aside role="status" className="rounded-xl border border-warning/40 bg-warning/10 px-4 py-3 text-sm">
        <p className="font-medium">{t(pending.length === 1 ? 'mapProposalAwaitsOne' : 'mapProposalsAwaitMany', { count: pending.length })}</p>
        <ul className="mt-1 text-xs text-muted-foreground">{[...counts].map(([threadId,count]) => <li key={threadId}><Link
          to="/projects/$projectId/threads/$threadId" params={{projectId,threadId}} className="hover:text-foreground hover:underline">
          {threads.data?.find(thread => thread.id === threadId)?.title ?? t('anotherConversation')} · {t('pendingCount', { count })}</Link></li>)}</ul>
      </aside>}
      <WaitingLink projectId={projectId} kind="map" />
      {(stage.data?.drift?.length ?? 0) > 0 && <aside aria-label={t('mapDrift')} className="rounded-xl border border-warning/40 bg-warning/10 px-4 py-3 text-sm">
        <h3 className="font-medium">{t('drift')}</h3><ul className="mt-1 text-xs">{stage.data?.drift?.map(d => <li key={d} dir="auto">{say(d)}</li>)}</ul></aside>}
      {stage.data && stage.data.map_revision > 0 && stage.data.missing.length > 0 && <aside role="status" className="rounded-xl border border-warning/40 bg-warning/10 px-4 py-3 text-sm">
        {t('missingMandatory', { parts: names.lacking(stage.data.missing) })}
      </aside>}
      <ReadLine read={stage} unread={t('mapStageUnread')} /><ReadLine read={proposals} unread={t('proposalsUnread')} />
      <div className="flex flex-wrap items-center gap-2">
        {approved && <Button size="lg" onClick={() => setCreating(true)}><Plus aria-hidden />{t('createPart')}</Button>}
        <Button size="lg" variant="outline" onClick={() => setCanvas(!canvas)}>{canvas ? t('showList') : t('showCanvas')}</Button>
        {selected && <Link to="/projects/$projectId/workspace" params={{projectId}} search={{view:'map'}}
          className="text-sm text-accent-line hover:underline">{t('projectRoot')}</Link>}
        {destination !== null && <span className="ms-auto flex items-center gap-2 text-xs text-muted-foreground">
          {t('destination', { destination: destination.content.title })}
          <Button size="xs" variant="ghost" onClick={() => setDestination(null)}>{t('useProjectRoot')}</Button>
        </span>}
      </div>
      {canvas ? detail.data?.part && selected
        ? <MapBranch key={selected} projectId={projectId} selected={detail.data.part} />
        : <MapScope projectId={projectId} branch={roots} />
        : <BranchRows projectId={projectId} branch={roots} choose={setDestination} />}
    </section>
    {side && <section className="min-w-0 space-y-4">
      {creating && approved && <PartEditor key="create" projectId={projectId} destination={destination} onCreated={() => setCreating(false)} />}
      {selected !== undefined && detail.isPending && <SkeletonContent label={t('loadingPart')} layout="form" />}
      <ReadLine read={detail} />
      {detail.data !== undefined && <Link to="/projects/$projectId/new" params={{ projectId }}
        search={{ anchor: `part:${detail.data.part.id}` }}
        className="inline-flex text-sm text-accent-line hover:underline">{t('planFromHere')}</Link>}
      {selected !== undefined && detail.data !== undefined && <PartTasks projectId={projectId} read={tasks} />}
      {detail.data !== undefined && <PartEditor key={selected} projectId={projectId} saved={detail.data} destination={destination} />}
      {selected !== undefined && detail.data !== undefined && <section aria-label={t('selectedPartChildren')}>
        <Section title={t('children')}><Branch key={selected} projectId={projectId} parent={selected} choose={setDestination} /></Section>
      </section>}
    </section>}
  </div>
}

/** The selected part's own tasks, by plan, as State scopes them. */
function PartTasks({ projectId, read }: { projectId: string; read: UseQueryResult<ProjectStateView> }) {
  const t = useMessages(designMessages)
  const part = read.data?.part
  return <section aria-label={t('relatedTasks')} className="space-y-2">
    <h3 className="text-sm font-medium">{t('relatedTasks')}</h3>
    {read.isPending && <SkeletonContent label={t('loadingRelatedTasks')} />}
    <ReadLine read={read} />
    {part != null && part.plans.length === 0 && <p className="text-xs text-muted-foreground">{t('noPlanTasks')}</p>}
    {part?.plans.map(plan => <div key={plan.plan_id} className="space-y-1 text-xs">
      <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: plan.workflow_id }} dir="auto" className="text-sm font-medium text-accent-line hover:underline">{plan.title}</Link>
      <ul className="space-y-0.5">{plan.tasks.map(task => <li key={task.number} className="flex flex-wrap gap-x-2">
        <Link to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task"
          params={{ projectId, workflowId: plan.workflow_id, version: String(plan.version), task: String(task.number) }}
          className="text-accent-line hover:underline"><Ltr>{taskLabel(task.number)}</Ltr> <bdi>{task.title}</bdi></Link>
        <TaskStateMark state={taskState(task)} />
        {task.access != null && <span className="text-muted-foreground">{accessText(task.access, t)}</span>}
      </li>)}</ul>
    </div>)}
    {part != null && part.plans_more > 0 && <p className="text-xs text-muted-foreground">{t('morePlans', { count: part.plans_more })}</p>}
  </section>
}

function MapBranch({projectId,selected}: {projectId:string;selected:Part}) {
  const branch = usePartPages(projectId,selected.id)
  return <MapScope projectId={projectId} branch={branch} selected={selected} />
}

function MapScope({projectId,branch,selected}: {
  projectId:string;branch:ReturnType<typeof usePartPages>;selected?:Part
}) {
  const t = useMessages(designMessages)
  const parts = selected ? [selected,...branch.items.filter(part => part.id !== selected.id)] : branch.items
  const [overlay,setOverlay] = useState(false)
  const standards = useQuery({...standardsQuery(projectId),enabled:overlay})
  return <div className="space-y-2">
    {branch.pending && <SkeletonContent label={t('loadingMapParts')} layout="graph" />}
    {branch.error && <ErrorLine error={branch.error} onRetry={branch.again} />}
    {!branch.pending && !branch.error && parts.length === 0 && <Nothing>{t('noPartsYet')}</Nothing>}
    {parts.length > 0 && <Button size="sm" variant="ghost" className="text-muted-foreground" aria-pressed={overlay}
      onClick={() => setOverlay(!overlay)}>{overlay ? t('hideAllowed') : t('showAllowed')}</Button>}
    {overlay && standards.isPending && <SkeletonContent label={t('loadingAllowed')} />}
    {overlay && <ReadLine read={standards} />}
    {parts.length > 0 && <MapCanvas parts={parts} projectId={projectId} selected={selected?.id}
      allowed={overlay ? standards.data?.base.parts : undefined} />}
    {branch.next && <Button size="sm" variant="secondary" disabled={branch.loading}
      onClick={() => void branch.more()}>{t('loadMoreMapParts')}</Button>}
  </div>
}

function Branch({ projectId, parent, choose }: { projectId: string; parent?: string; choose: (part: Part) => void }) {
  const branch = usePartPages(projectId, parent)
  return <BranchRows projectId={projectId} branch={branch} choose={choose} />
}

function BranchRows({projectId,branch,choose}: {
  projectId:string;branch:ReturnType<typeof usePartPages>;choose:(part:Part) => void
}) {
  const t = useMessages(designMessages)
  return <div className="space-y-2">
    {branch.pending && <SkeletonContent label={t('loadingParts')} />}
    {branch.items.map(part => <TreeRow key={part.id} projectId={projectId} part={part} choose={choose} />)}
    {branch.next && <Button size="sm" variant="secondary" disabled={branch.loading} onClick={() => void branch.more()}>{t('loadMore')}</Button>}
    {branch.error && <ErrorLine error={branch.error} onRetry={branch.again} />}
  </div>
}

function TreeRow({ projectId, part, choose }: { projectId: string; part: Part; choose: (part: Part) => void }) {
  const t = useMessages(designMessages)
  const [expanded, setExpanded] = useState(false)
  return <div>
    <div className="rounded-xl border border-border bg-card">
      <div data-part-id={part.id} className="flex items-center gap-2 px-3 py-2 text-sm">
        <Button size="icon-sm" variant="ghost" aria-label={t(expanded ? 'collapseRow' : 'expandRow', { title: part.content.title })} onClick={() => setExpanded(!expanded)}>
          <ChevronRight aria-hidden className={cn('rtl:rotate-180', expanded && 'rotate-90 rtl:rotate-90')} /></Button>
        <Link to="/projects/$projectId/workspace" params={{ projectId }} search={{ view: 'map', part: part.id }} className="flex-1 font-medium hover:underline" dir="auto">{part.content.title}</Link>
        <Button size="icon-sm" variant="ghost" aria-label={t('destinationOf', { title: part.content.title })} title={t('useAsDestination')} onClick={() => choose(part)}><CornerDownRight aria-hidden className="rtl:-scale-x-100" /></Button>
      </div>
      <div className="border-t border-border/70 px-4 py-3 text-muted-foreground"><MapPartDetails content={part.content} projectId={projectId} /></div>
    </div>
    {expanded && <div className="ms-4 mt-1 border-s border-border ps-2"><Branch projectId={projectId} parent={part.id} choose={choose} /></div>}
  </div>
}
