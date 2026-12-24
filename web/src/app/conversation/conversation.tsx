import { RequestWait } from '../request-wait'
import { DesignerRunning } from './design-scope'
import { DesignTargets } from './design-targets'
import { SkeletonContent } from '@/components/ui/skeleton'
// One job: the open conversation's pane — header, messages, composer, and
// the plan, subagent or background tasks shown beside them.

import { useQuery } from '@tanstack/react-query'
import { Link, getRouteApi, useNavigate } from '@tanstack/react-router'
import { cn } from 'cn'
import { Code2, MessageSquare } from 'lucide-react'
import type { Viewport } from '@xyflow/react'
import { useCallback, useLayoutEffect, useRef, useState } from 'react'
import { agentsQuery } from '@/api/aylul-profiles'
import type { Plan, PlanTask } from '@/api/workflows'
import type { ProjectExecution } from '@/api/runs'
import type { MockupSelection } from '@/api/mockups'
import type { Project } from '@/api/projects'
import type { PlanningThread, ThreadEntry } from '@/api/threads'
import { harnessesQuery } from '@/api/harnesses'
import { conversationRolesQuery, roleAppearance } from '@/api/conversation-roles'
import { projectsQuery } from '@/api/projects'
import { threadQuery, threadsQuery } from '@/api/threads'
import { type PlanShowFrame, type SubagentCard, toLimits } from '@/stream'
import {UseWithCompanion} from '@/app/desktop'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { conversationMessages } from './conversation-messages'
import { MockupBrowser } from '../mockup-browser'
import { useCarriedSend } from './carried-send'
import { CliPicker } from './cli-picker'
import { AgentBoard } from './agent-board'
import { AnchorChip } from './anchor-chip'
import { BackgroundTasks } from './background-tasks'
import { Composer } from './composer'
import { ConversationDock, type ConversationDockState } from './conversation-dock'
import { ConversationHeader } from './conversation-header'
import { ContextRing } from './context-ring'
import { ContextRecordPanel } from './context-record-panel'
import { DeletedConversation } from './deleted-conversation'
import { DockExecutors } from './dock-executors'
import { DockPlans } from './dock-plans'
import type { PointedTask } from './focus-chip'
import { Messages } from './messages'
import { PlanSidePanel, type SideShown } from './plan-side-panel'
import { StatusBadge } from './status-badge'
import { StageChip } from './stage-chip'
import { StreamBanner } from './stream-banner'
import { SubagentPanel } from './subagent-panel'
import { subagentOf } from './tool-text'
import { usePublishActivity } from '../activity-presence'
import { useActivityVisual } from './use-activity-visual'
import { useConversation } from './use-conversation'
import { useSession } from './use-session'
import { WaitingMessages } from './waiting-messages'

const route = getRouteApi('/projects/$projectId/threads/$threadId')

/** Threads without a CLI use Claude Code. */
export const DEFAULT_HARNESS = 'claude-code'
const SHOW_PLANNER_MODE_SWITCH = false

/** The route's component. Keyed by thread, so switching conversations starts
 * the next one's state from nothing rather than from the last one's. */
export function ConversationRoute() {
  const t = useMessages(conversationMessages)
  const { projectId, threadId } = route.useParams()
  const project = useQuery(projectsQuery).data?.find((p) => p.id === projectId)
  const list = useQuery(threadsQuery(projectId))
  const listed = list.data?.find((item) => item.id === threadId)
  const historical = useQuery({
    ...threadQuery(threadId),
    enabled: list.isSuccess && listed === undefined,
    retry: false,
  })
  const thread = listed ?? historical.data
  // A deleted thread must never mount the component that opens its session.
  if (thread === undefined) {
    const error = list.error ?? historical.error
    return <div className="p-6">{error !== null ? <ErrorLine error={error} /> : <><SkeletonContent label={t('loadingConversation')} layout="conversation" /><RequestWait pending requestKey={threadId}/></>}</div>
  }
  if (thread.removed_at != null) {
    return <DeletedConversation key={threadId} thread={thread} projectId={projectId} />
  }
  return (
    <Conversation
      key={threadId}
      projectId={projectId}
      threadId={threadId}
      thread={thread}
      project={project}
    />
  )
}

type ConversationPanel =
  | { kind: 'subagent'; id: string }
  | { kind: 'tasks' }
  | { kind: 'context'; operationId: string }

function Conversation({
  projectId,
  threadId,
  thread,
  project,
}: {
  projectId: string
  threadId: string
  thread: PlanningThread | undefined
  project: Project | undefined
}) {
  const t = useMessages(conversationMessages)
  const navigate = useNavigate()
  const parentId = thread?.design_parent_thread_id
  const parent = useQuery(threadsQuery(projectId)).data?.find(item => item.id === parentId)
  const [side, setSide] = useState<ConversationPanel | null>(null)
  const [dock, setDock] = useState<ConversationDockState>({ open: false, tabs: [], active: null })
  const layout = useRef<HTMLDivElement>(null)
  const dockButton = useRef<HTMLButtonElement>(null)
  const messageBox = useRef<HTMLTextAreaElement>(null)
  const restoreComposer = useRef(false)
  const [shownPlan, setShownPlan] = useState<SideShown | null>(null)
  const [selectedExecution, setSelectedExecution] = useState<ProjectExecution | null>(null)
  const [selectedMockup, setSelectedMockup] = useState<MockupSelection | null>(null)
  const planViewport = useRef<{ workflowId: string; viewport: Viewport } | null>(null)
  const [containerWidth, setContainerWidth] = useState<number | null>(null)
  useLayoutEffect(() => {
    const container = layout.current
    if (container === null) return
    const width = container.getBoundingClientRect().width
    if (width > 0) setContainerWidth(Math.floor(width))
    const observer = new ResizeObserver(entries => {
      const next = entries[0]?.contentRect.width
      if (next !== undefined && next > 0) setContainerWidth(Math.floor(next))
    })
    observer.observe(container)
    return () => observer.disconnect()
  }, [])
  const [pointed, setPointed] = useState<PointedTask | null>(null)
  const [view, setView] = useState<'chat' | 'agent'>('chat')
  const openMockup = useCallback((selection: MockupSelection) => {
    setSide(null)
    setSelectedMockup(selection)
    setDock(current => ({
      open: true,
      tabs: current.tabs.includes('mockups') ? current.tabs : [...current.tabs, 'mockups'],
      active: 'mockups',
    }))
  }, [])
  const openPlan = (shown: SideShown) => {
    setSide(null)
    if (shown.taskNumber !== null || planViewport.current?.workflowId !== shown.workflowId) {
      planViewport.current = null
    }
    setShownPlan(shown)
    setDock(current => ({
      open: true,
      tabs: current.tabs.includes('plans') ? current.tabs : [...current.tabs, 'plans'],
      active: 'plans',
    }))
  }
  // Only a live `plan-show` for this tab arrives here (see `useConversation`).
  const showHere = (show: PlanShowFrame) => {
    if (show.place === 'side') {
      openPlan({ workflowId: show.workflowId, taskNumber: show.taskNumber })
    } else if (show.place === 'page') {
      void navigate({
        to: '/projects/$projectId/workflows/$workflowId',
        params: { projectId, workflowId: show.workflowId },
      })
    }
  }
  // In the version and at the revision the person was looking at. Stable, as
  // is `openAgent`, so a streamed delta does not redraw every message.
  const onPointAt = useCallback(
    (plan: Plan, task: PlanTask) => setPointed({ workflowId: plan.id, revision: plan.revision, task }),
    [],
  )
  const c = useConversation(threadId, showHere, projectId)
  const activity = useActivityVisual(threadId, c)
  usePublishActivity(projectId, threadId, activity.state)
  // Open the session with the conversation so its menus are ready for the first message.
  const session = useSession(threadId)
  const carried = useCarriedSend(threadId)
  const harness = thread?.harness ?? DEFAULT_HARNESS
  const projectWorkspace = harness !== 'aylul' && project?.assistant !== true
  const roleId = projectWorkspace ? thread?.agent_role : null
  const { data: catalog } = useQuery({ ...conversationRolesQuery(projectId), enabled: roleId != null })
  const role = roleId == null ? undefined : roleAppearance(catalog, roleId)
  const narrow = containerWidth !== null && containerWidth < 736
  const narrowDock = projectWorkspace && dock.open && side === null && narrow
  useLayoutEffect(() => {
    if (narrowDock || !restoreComposer.current) return
    restoreComposer.current = false
    messageBox.current?.focus()
  }, [narrowDock])
  const closeDock = () => {
    setDock(current => ({ ...current, open: false }))
    dockButton.current?.focus()
  }
  const info = useQuery(harnessesQuery).data?.find((h) => h.kind === harness)
  // The kind itself until the list has answered.
  const label = info?.label ?? harness
  const configuredAgents = useQuery({ ...agentsQuery, enabled: harness === 'aylul' })
  const agentLabel = configuredAgents.data === undefined ? '…' :
    configuredAgents.data.agents.find(a => a.slug === thread?.profile)?.name ?? t('deletedAgent')
  // Limits are account-wide: reported live on this stream, else as the
  // daemon last kept them for the harness.
  const limits = c.limits ?? (info?.limits == null ? null : toLimits(info.limits))
  const live = Object.values(c.stream.subagents)
  const agentCard = side?.kind === 'subagent' ? cardOf(side.id, c.entries.data ?? [], live) : null
  const contextState = side?.kind === 'context'
    ? c.operations?.find(op => op.id === side.operationId)?.invocation?.planning_context
    : null
  const modelLabel =
    session.state === 'ready'
      ? (session.choices.models.find((m) => m.id === session.choices.current.model)?.label ??
        session.choices.current.model)
      : label
  const openAgent = useCallback((id: string) => {
    setSide({ kind: 'subagent', id })
  }, [])
  const openContext = useCallback((operationId: string) => {
    setSide({ kind: 'context', operationId })
  }, [])

  return (
    <div className="flex h-full min-h-0 flex-col">
      <ConversationHeader
        title={thread?.title ?? t('conversation')}
        role={role}
        dockButtonRef={dockButton}
        dockOpen={side === null && dock.open}
        onToggleDock={projectWorkspace ? () => {
          setSide(null)
          setDock(current => ({ ...current, open: side !== null || !current.open }))
        } : undefined}
        details={<>
            <p className="truncate text-xs text-faint-foreground">
              <bdi>{harness === 'aylul' ? agentLabel : project?.name ?? '…'}</bdi>
              {role && <> · <bdi>{role.label}</bdi></>}
            </p>
            {parent && <Link className="text-xs text-primary underline" to="/projects/$projectId/threads/$threadId"
              params={{ projectId, threadId: parent.id }}>{t('backToPlanner')}</Link>}
            {roleId === 'planner' && <>
              <StageChip projectId={projectId} />
              <AnchorChip projectId={projectId} threadId={threadId} />
            </>}
        </>}
        status={<StatusBadge running={c.running} latest={c.latest} activity={activity} />}
        controls={<>
            {(!projectWorkspace || SHOW_PLANNER_MODE_SWITCH) && <div
              role="group"
              aria-label={t('mode')}
              className="flex items-center rounded-xl border border-accent-line/25 bg-card p-0.5"
            >
              {(
                [
                  ['chat', 'chatMode', MessageSquare],
                  ['agent', 'agentMode', Code2],
                ] as const
              ).map(([id, text, Icon]) => (
                <button
                  key={id}
                  type="button"
                  aria-pressed={view === id}
                  onClick={() => setView(id)}
                  className={cn(
                    'flex items-center gap-1.5 rounded-lg px-2.5 py-1 text-xs font-medium transition-colors',
                    view === id ? 'pill-active' : 'text-muted-foreground hover:text-foreground',
                  )}
                >
                  <Icon aria-hidden className="size-3.5" />
                  <span>{t(text)}</span>
                </button>
              ))}
            </div>}
            {c.stream.tasks.length > 0 && <button type="button" aria-expanded={side?.kind === 'tasks'} onClick={() => setSide({ kind: 'tasks' })} className="text-xs text-muted-foreground hover:text-foreground">
              {t('backgroundRunning', { n: c.stream.tasks.filter(task => task.state === 'running').length })}
            </button>}
            <CliPicker
              projectId={projectId}
              threadId={threadId}
              harness={harness}
              label={label}
              assistant={project?.assistant === true}
              // A fork keeps its source's harness because another harness cannot continue that session.
              locked={thread?.agent_role === 'ui_ux' || c.latest !== null || thread?.forked_from_thread != null}
            />
            <UseWithCompanion
              threadId={threadId}
              profile={thread?.profile ?? null}
              harness={harness}
            />
        </>}
      />
      {thread?.agent_role === 'ui_ux' && !narrowDock && <DesignTargets projectId={projectId}
        thread={thread} selected={thread.targets ?? []} running={!c.known || c.running !== null} />}
      <div ref={layout} className="flex min-h-0 flex-1">
      <div hidden={narrowDock} className={cn('min-w-0 flex-1', !narrowDock && 'flex flex-col')}>
        <StreamBanner
          connection={c.stream.connection}
          problem={c.stream.problem}
          retry={c.stream.retry}
        />
        <RequestWait pending={c.entries.isPending || c.operationRead.isPending || session.state==='connecting'}
          requestKey={threadId} />
        {c.operationRead.isError && <ErrorLine error={c.operationRead.error} onRetry={c.operationRead.isFetching ? undefined : ()=>void c.operationRead.refetch()}/>}
        {c.entries.error !== null && (
          <div className="px-6 pt-3">
            <ErrorLine error={c.entries.error} onRetry={c.entries.isFetching ? undefined : ()=>void c.entries.refetch()} />
          </div>
        )}
        {view === 'agent' ? (
          <AgentBoard
            title={thread?.title ?? t('conversation')}
            projectName={project?.name ?? '…'}
            agentLabel={harness === 'aylul' ? agentLabel : label}
            modelLabel={modelLabel}
            entries={c.entries.data}
            tools={c.stream.tools}
            todos={c.stream.todos}
            subagents={live}
            running={c.running}
            latest={c.latest}
            thinking={c.thinking}
            activity={activity}
            label={c.label}
            context={c.context}
            onOpenSubagent={openAgent}
          />
        ) : (
          <DesignerRunning.Provider value={!c.known || c.running !== null}>
          <Messages
            entries={c.entries.data}
            history={c.entries}
            loading={!c.stream.caughtUp}
            reply={c.reply}
            running={c.running !== null}
            thinking={c.thinking}
            activity={activity}
            label={c.label}
            operations={c.operations}
            models={session.state === 'ready' ? session.choices.models : []}
            harness={harness}
            toolSource={{ kind: 'thread', id: threadId }}
            emptyText={thread?.agent_role === 'ui_ux' ? t('askDesignerScreens') : undefined}
            forkFrom={(roleId === 'planner' || !projectWorkspace) && c.known && c.running === null ? { projectId, threadId } : null}
            projectId={projectId}
            onPointAt={onPointAt}
            subagents={live}
            tools={c.stream.tools}
            todos={c.stream.todos}
            onOpenSubagent={openAgent}
            onOpenContext={openContext}
            onOpenMockup={openMockup}
          />
          </DesignerRunning.Provider>
        )}
        <WaitingMessages threadId={threadId} running={c.running !== null} />
        <Composer
          // A late anchor handoff replaces the composer that was locked during that write.
          key={carried?.anchor === undefined ? undefined : carried.attempt.commandId}
          to={{ threadId }}
          agentRole={thread?.agent_role ?? undefined}
          carried={carried}
          harness={harness}
          harnessLabel={label}
          session={session}
          running={c.running}
          directory={project?.directory}
          known={c.known}
          commands={c.commands}
          agentProfile={configuredAgents.data?.agents.find(a => a.slug === thread?.profile && !a.deleted)?.slug}
          ring={<ContextRing usage={c.context} limits={limits} />}
          onStarted={c.started}
          pointed={roleId === 'planner' ? pointed : null}
          inputRef={messageBox}
          // A task clicked while a different chip is being dismissed stays selected.
          onPointed={(done) => setPointed((now) => (now === done ? null : now))}
        />
      </div>
      {side?.kind === 'tasks' && <BackgroundTasks threadId={threadId} tasks={c.stream.tasks} onClose={() => setSide(null)} />}
      {agentCard !== null && (
        <SubagentPanel key={agentCard.id} card={agentCard} onClose={() => setSide(null)} />
      )}
      {side?.kind === 'context' && contextState != null && (
        <ContextRecordPanel operationId={side.operationId} state={contextState} onClose={() => setSide(null)} />
      )}
      {projectWorkspace && (
        <ConversationDock mockupsOnly={roleId != null && roleId !== 'planner'} state={dock} onStateChange={next => {
          if (!next.tabs.includes('plans')) {
            setShownPlan(null)
            planViewport.current = null
          }
          if (!next.tabs.includes('executors')) setSelectedExecution(null)
          setDock(next)
        }} containerWidth={containerWidth}
          narrow={narrow} suspended={side !== null} onClose={closeDock}
        >
          {({ narrow }) => {
            if (dock.active === 'executors') {
              return <DockExecutors projectId={projectId} selected={selectedExecution} onSelectAttempt={setSelectedExecution} />
            }
            if (dock.active === 'mockups') {
              return <MockupBrowser projectId={projectId} designThreadId={thread?.agent_role === 'ui_ux' ? threadId : undefined}
                selection={selectedMockup} onSelect={setSelectedMockup} parentId={parent?.id} />
            }
            if (shownPlan === null) return <DockPlans projectId={projectId} onOpenPlan={openPlan} />
            return (
              <PlanSidePanel key={shownPlan.workflowId} shown={shownPlan} projectId={projectId}
                onClose={() => setShownPlan(null)}
                initialViewport={planViewport.current?.workflowId === shownPlan.workflowId ? planViewport.current.viewport : undefined}
                onViewportChange={viewport => { planViewport.current = { workflowId: shownPlan.workflowId, viewport } }}
                onPointAt={(plan, task) => {
                  onPointAt(plan, task)
                  if (narrow) {
                    restoreComposer.current = true
                    setDock(current => ({ ...current, open: false }))
                  }
                }}
              />
            )
          }}
        </ConversationDock>
      )}
      </div>
    </div>
  )
}

/** Subagent `id`'s card: its entry once written, else as the stream last
 * sent it. */
function cardOf(
  id: string,
  entries: readonly ThreadEntry[],
  live: readonly SubagentCard[],
): SubagentCard | null {
  for (const entry of entries) {
    const card = subagentOf(entry)
    if (card?.id === id) return card
  }
  return live.find((card) => card.id === id) ?? null
}
