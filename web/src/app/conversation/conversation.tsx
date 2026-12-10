import { SkeletonContent } from '@/components/ui/skeleton'
// One job: the open conversation's pane — header, messages, composer, and
// the plan, subagent or background tasks shown beside them.

import { useQuery } from '@tanstack/react-query'
import { getRouteApi, useNavigate } from '@tanstack/react-router'
import { cn } from 'cn'
import { Code2, MessageSquare } from 'lucide-react'
import { useCallback, useLayoutEffect, useRef, useState } from 'react'
import { agentsQuery } from '@/api/aylul-profiles'
import type { Plan, PlanTask } from '@/api/workflows'
import type { Project } from '@/api/projects'
import type { PlanningThread, ThreadEntry } from '@/api/threads'
import { harnessesQuery } from '@/api/harnesses'
import { projectsQuery } from '@/api/projects'
import { threadQuery, threadsQuery } from '@/api/threads'
import { type PlanShowFrame, type SubagentCard, toLimits } from '@/stream'
import {UseWithCompanion} from '@/app/desktop'
import { ErrorLine } from '../error-line'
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
import type { PointedTask } from './focus-chip'
import { Messages } from './messages'
import { PlanSidePanel, type SideShown } from './plan-side-panel'
import { StatusBadge } from './status-badge'
import { StageChip } from './stage-chip'
import { StreamBanner } from './stream-banner'
import { SubagentPanel } from './subagent-panel'
import { subagentOf } from './tool-text'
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
  const { projectId, threadId } = route.useParams()
  const project = useQuery(projectsQuery).data?.find((p) => p.id === projectId)
  const list = useQuery(threadsQuery(projectId))
  const listed = list.data?.find((t) => t.id === threadId)
  const historical = useQuery({
    ...threadQuery(threadId),
    enabled: list.isSuccess && listed === undefined,
    retry: false,
  })
  const thread = listed ?? historical.data
  // A deleted thread must never mount the component that opens its session.
  if (thread === undefined) {
    const error = list.error ?? historical.error
    return <div className="p-6">{error !== null ? <ErrorLine error={error} /> : <SkeletonContent label="Loading conversation…" layout="conversation" />}</div>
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
  | { kind: 'plan'; shown: SideShown }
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
  const navigate = useNavigate()
  const [side, setSide] = useState<ConversationPanel | null>(null)
  const [dock, setDock] = useState<ConversationDockState>({ open: false, tabs: [], active: null })
  const layout = useRef<HTMLDivElement>(null)
  const dockButton = useRef<HTMLButtonElement>(null)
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
  // Only a live `plan-show` for this tab arrives here (see `useConversation`).
  const showHere = (show: PlanShowFrame) => {
    if (show.place === 'side') {
      setSide({ kind: 'plan', shown: { workflowId: show.workflowId, taskNumber: show.taskNumber } })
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
  // Open the session with the conversation so its menus are ready for the first message.
  const session = useSession(threadId)
  const carried = useCarriedSend(threadId)
  const harness = thread?.harness ?? DEFAULT_HARNESS
  const planner = harness !== 'aylul' && project?.assistant !== true
  const narrow = containerWidth !== null && containerWidth < 736
  const narrowDock = planner && dock.open && side === null && narrow
  const closeDock = () => {
    setDock(current => ({ ...current, open: false }))
    dockButton.current?.focus()
  }
  const info = useQuery(harnessesQuery).data?.find((h) => h.kind === harness)
  // The kind itself until the list has answered.
  const label = info?.label ?? harness
  const configuredAgents = useQuery({ ...agentsQuery, enabled: harness === 'aylul' })
  const agentLabel = configuredAgents.data === undefined ? '…' :
    configuredAgents.data.agents.find(a => a.slug === thread?.profile)?.name ?? 'Deleted agent'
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
        title={thread?.title ?? 'Conversation'}
        dockButtonRef={dockButton}
        dockOpen={side === null && dock.open}
        onToggleDock={planner ? () => {
          setSide(null)
          setDock(current => ({ ...current, open: side !== null || !current.open }))
        } : undefined}
        details={<>
            <p className="truncate text-xs text-faint-foreground">
              <bdi>{harness === 'aylul' ? agentLabel : project?.name ?? '…'}</bdi>
              {project?.assistant === true ? null : ' · Planner'}
            </p>
            {harness !== 'aylul' && <>
              <StageChip projectId={projectId} />
              <AnchorChip projectId={projectId} threadId={threadId} />
            </>}
        </>}
        status={<StatusBadge running={c.running} latest={c.latest} />}
        controls={<>
            {(!planner || SHOW_PLANNER_MODE_SWITCH) && <div
              role="group"
              aria-label="Mode"
              className="flex items-center rounded-xl border border-accent-line/25 bg-card p-0.5"
            >
              {(
                [
                  ['chat', 'Chat Mode', MessageSquare],
                  ['agent', 'Agent Mode', Code2],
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
                  <span>{text}</span>
                </button>
              ))}
            </div>}
            {c.stream.tasks.length > 0 && <button type="button" aria-expanded={side?.kind === 'tasks'} onClick={() => setSide({ kind: 'tasks' })} className="text-xs text-muted-foreground hover:text-foreground">
              Background tasks: {c.stream.tasks.filter(task => task.state === 'running').length} running
            </button>}
            <CliPicker
              projectId={projectId}
              threadId={threadId}
              harness={harness}
              label={label}
              assistant={project?.assistant === true}
              // A fork keeps its source's harness because another harness cannot continue that session.
              locked={c.latest !== null || thread?.forked_from_thread != null}
            />
            <UseWithCompanion
              threadId={threadId}
              profile={thread?.profile ?? null}
              harness={harness}
            />
        </>}
      />
      <div ref={layout} className="flex min-h-0 flex-1">
      <div hidden={narrowDock} className={cn('min-w-0 flex-1', !narrowDock && 'flex flex-col')}>
        <StreamBanner
          connection={c.stream.connection}
          problem={c.stream.problem}
          retry={c.stream.retry}
        />
        {c.entries.isError && (
          <div className="px-6 pt-3">
            <ErrorLine error={c.entries.error} />
          </div>
        )}
        {view === 'agent' ? (
          <AgentBoard
            title={thread?.title ?? 'Conversation'}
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
            label={c.label}
            context={c.context}
            onOpenSubagent={openAgent}
          />
        ) : (
          <Messages
            entries={c.entries.data}
            loading={!c.stream.caughtUp}
            reply={c.reply}
            running={c.running !== null}
            thinking={c.thinking}
            label={c.label}
            operations={c.operations}
            models={session.state === 'ready' ? session.choices.models : []}
            harness={harness}
            forkFrom={c.known && c.running === null ? { projectId, threadId } : null}
            projectId={projectId}
            onPointAt={onPointAt}
            subagents={live}
            tools={c.stream.tools}
            todos={c.stream.todos}
            onOpenSubagent={openAgent}
            onOpenContext={openContext}
          />
        )}
        <WaitingMessages threadId={threadId} running={c.running !== null} />
        <Composer
          // A late anchor handoff replaces the composer that was locked during that write.
          key={carried?.anchor === undefined ? undefined : carried.attempt.commandId}
          to={{ threadId }}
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
          pointed={pointed}
          // Only the chip that was sent or dismissed: a task clicked meanwhile stays.
          onPointed={(done) => setPointed((now) => (now === done ? null : now))}
        />
      </div>
      {side?.kind === 'tasks' && <BackgroundTasks threadId={threadId} tasks={c.stream.tasks} onClose={() => setSide(null)} />}
      {side?.kind === 'plan' && (
        <PlanSidePanel
          // Another version is another graph, fitted afresh.
          key={side.shown.workflowId}
          shown={side.shown}
          projectId={projectId}
          onClose={() => setSide(null)}
          onPointAt={onPointAt}
        />
      )}
      {agentCard !== null && (
        <SubagentPanel key={agentCard.id} card={agentCard} onClose={() => setSide(null)} />
      )}
      {side?.kind === 'context' && contextState != null && (
        <ContextRecordPanel operationId={side.operationId} state={contextState} onClose={() => setSide(null)} />
      )}
      {planner && (
        <ConversationDock state={dock} onStateChange={setDock} containerWidth={containerWidth}
          narrow={narrow} suspended={side !== null} onClose={closeDock}
        >
          {() => <SkeletonContent label={dock.active === 'plans' ? 'Reading plans…' : 'Reading executions…'} layout="detail" />}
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
