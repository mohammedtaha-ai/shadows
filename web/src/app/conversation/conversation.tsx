import { tr } from '@/i18n'
import { RequestWait } from '../request-wait'
import { DesignerRunning } from './design-scope'
import { DesignTargets } from './design-targets'
import { SkeletonContent } from '@/components/ui/skeleton'
// One job: the open conversation's pane — header, messages, composer — and
// what it draws in the shell's side panel: its details, its edits, a subagent.

import { useQuery } from '@tanstack/react-query'
import { Link, getRouteApi, useNavigate } from '@tanstack/react-router'
import { cn } from 'cn'
import { Code2, MessageSquare } from 'lucide-react'
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { agentsQuery } from '@/api/aylul-profiles'
import type { Plan, PlanTask } from '@/api/workflows'
import type { MockupSelection } from '@/api/mockups'
import type { Project } from '@/api/projects'
import type { PlanningThread, ThreadEntry } from '@/api/threads'
import { harnessesQuery, modeLabel, policyOf } from '@/api/harnesses'
import { conversationRolesQuery, roleAppearance } from '@/api/conversation-roles'
import { openQuestions } from '@/api/questions'
import { projectsQuery } from '@/api/projects'
import { threadQuery, threadsQuery } from '@/api/threads'
import { type PlanShowFrame, type SubagentCard, toLimits } from '@/stream'
import {UseWithCompanion} from '@/app/desktop'
import { PanelContent, usePanels } from '@/app/panels'
import { QuoteArea } from '@/app/quote'
import { inThread } from '@/app/unsent'
import { ErrorLine } from '../error-line'
import { useCarriedSend } from './carried-send'
import { CliPicker } from './cli-picker'
import { AgentBoard } from './agent-board'
import { AnchorChip } from './anchor-chip'
import { Composer } from './composer'
import { ConversationHeader } from './conversation-header'
import { ContextRing } from './context-ring'
import { ContextRecordPanel } from './context-record-panel'
import { DeletedConversation } from './deleted-conversation'
import type { PointedTask } from './focus-chip'
import { Messages } from './messages'
import { StatusBadge } from './status-badge'
import { StageChip } from './stage-chip'
import { editsOf } from './file-edits'
import { SessionDetails } from './session-details'
import { SessionEdits } from './session-edits'
import { StreamBanner } from './stream-banner'
import { SubagentPanel } from './subagent-panel'
import { subagentOf } from './tool-text'
import { usePublishActivity } from '../activity-presence'
import { useActivityVisual } from './use-activity-visual'
import { useConversation } from './use-conversation'
import { useSession } from './use-session'
import { QuestionDock } from './question-dock'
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
    return <div className="p-6">{error !== null ? <ErrorLine error={error} /> : <><SkeletonContent label={tr('conversation.loadingConversation')} layout="conversation" /><RequestWait pending requestKey={threadId}/></>}</div>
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
  const parentId = thread?.design_parent_thread_id
  const parent = useQuery(threadsQuery(projectId)).data?.find(item => item.id === parentId)
  const panels = usePanels()
  const openPanel = panels.open
  const messageBox = useRef<HTMLTextAreaElement>(null)
  const [pointed, setPointed] = useState<PointedTask | null>(null)
  const [view, setView] = useState<'chat' | 'agent'>('chat')
  const [subagentId, setSubagentId] = useState<string | null>(null)
  const [recordOf, setRecordOf] = useState<string | null>(null)
  const openMockup = useCallback((selection: MockupSelection) => openPanel('mockups', selection), [openPanel])
  // Only a live `plan-show` for this tab arrives here (see `useConversation`).
  const showHere = (show: PlanShowFrame) => {
    if (show.place === 'side') {
      openPanel('plan', { workflowId: show.workflowId, taskNumber: show.taskNumber })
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
  // The plan panel points the next message at a task; on a narrow page it then closes, and the person types.
  const { offerConversation, narrow } = panels
  useEffect(() => offerConversation({ pointAt: (plan, task) => {
    onPointAt(plan, task)
    if (narrow) requestAnimationFrame(() => messageBox.current?.focus())
  } }), [offerConversation, narrow, onPointAt])
  const c = useConversation(threadId, showHere, projectId)
  const [refused, setRefused] = useState<ReadonlySet<string>>(new Set())
  const entries = c.entries.data
  // An old link's window does not hold what came after its last entry.
  const asked = useMemo(() => c.entries.hasNewer ? []
    : openQuestions(entries ?? []).filter(entry => !refused.has(entry.id)), [entries, c.entries.hasNewer, refused])
  // A question that waits stands above the message box, and takes its place here once it is answered.
  const told = useMemo(() => asked.length === 0 ? entries : entries?.filter(entry => !asked.includes(entry)), [entries, asked])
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
  const harnesses = useQuery(harnessesQuery).data
  const info = harnesses?.find((h) => h.kind === harness)
  // The kind itself until the list has answered.
  const label = info?.label ?? harness
  const configuredAgents = useQuery({ ...agentsQuery, enabled: harness === 'aylul' })
  const agentLabel = configuredAgents.data === undefined ? '…' :
    configuredAgents.data.agents.find(a => a.slug === thread?.profile)?.name ?? tr('conversation.deletedAgent')
  // Limits are account-wide: reported live on this stream, else as the
  // daemon last kept them for the harness.
  const limits = c.limits ?? (info?.limits == null ? null : toLimits(info.limits))
  const live = Object.values(c.stream.subagents)
  const agentCard = subagentId !== null ? cardOf(subagentId, c.entries.data ?? [], live) : null
  const recordState = recordOf !== null
    ? c.operations?.find(op => op.id === recordOf)?.invocation?.planning_context
    : null
  const modelLabel =
    session.state === 'ready'
      ? (session.choices.models.find((m) => m.id === session.choices.current.model)?.label ??
        session.choices.current.model)
      : label
  const openAgent = useCallback((id: string) => {
    setSubagentId(id)
    openPanel('subagent')
  }, [openPanel])
  const openContext = useCallback((operationId: string) => {
    setRecordOf(operationId)
    openPanel('record')
  }, [openPanel])
  const edits = useMemo(() => editsOf(c.entries.data ?? []), [c.entries.data])
  const cliLocked = thread?.agent_role === 'ui_ux' || c.latest !== null || thread?.forked_from_thread != null
  const current = session.state === 'ready' ? session.choices.current : null
  const facts = [
    ...(role ? [{ label: tr('conversation.role'), value: role.label }] : harness === 'aylul' ? [{ label: tr('conversation.agent'), value: agentLabel }] : []),
    { label: tr('conversation.runsOn'), value: label },
    { label: tr('conversation.model'), value: modelLabel },
    ...(current?.effort ? [{ label: tr('conversation.effort'), value: current.effort }] : []),
    ...(current?.mode ? [{ label: tr('conversation.mode'), value: modeLabel(policyOf(harnesses, harness), current.mode) }] : []),
  ]

  return (
    <QuoteArea speaker={harness === 'aylul' ? agentLabel : role?.label ?? tr('conversation.planner')} place={inThread(threadId)}>
      <div className="flex h-full min-h-0 flex-col">
        <ConversationHeader
          title={thread?.title ?? tr('conversation.conversation')}
          role={role}
          details={<>
              <p className="truncate text-xs text-faint-foreground">
                <bdi>{harness === 'aylul' ? agentLabel : project?.name ?? '…'}</bdi>
                {role && <> · <bdi>{role.label}</bdi></>}
              </p>
              {parent && <Link className="text-xs text-primary underline" to="/projects/$projectId/threads/$threadId"
                params={{ projectId, threadId: parent.id }}>{tr('conversation.backToPlanner')}</Link>}
              {roleId === 'planner' && <>
                <StageChip projectId={projectId} />
                <AnchorChip projectId={projectId} threadId={threadId} />
              </>}
          </>}
          status={<StatusBadge running={c.running} latest={c.latest} activity={activity} />}
          controls={<>
              {(!projectWorkspace || SHOW_PLANNER_MODE_SWITCH) && <div
                role="group"
                aria-label={tr('conversation.mode')}
                className="flex items-center rounded-xl border border-accent-line/25 bg-card p-0.5"
              >
                {(
                  [
                    ['chat', tr('conversation.chatMode'), MessageSquare],
                    ['agent', tr('conversation.agentMode'), Code2],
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
              {c.stream.tasks.length > 0 && <button type="button" onClick={() => openPanel('details')} className="text-xs text-muted-foreground hover:text-foreground max-sm:hidden">
                {tr('conversation.backgroundTasksRunning', { count: c.stream.tasks.filter(task => task.state === 'running').length })}
              </button>}
              <span className={cliLocked ? 'max-sm:hidden' : undefined}><CliPicker
                projectId={projectId}
                threadId={threadId}
                harness={harness}
                label={label}
                assistant={project?.assistant === true}
                // A fork keeps its source's harness because another harness cannot continue that session.
                locked={cliLocked}
              /></span>
              <UseWithCompanion
                threadId={threadId}
                profile={thread?.profile ?? null}
                harness={harness}
              />
          </>}
        />
        {thread?.agent_role === 'ui_ux' && <DesignTargets projectId={projectId}
          thread={thread} selected={thread.targets ?? []} running={!c.known || c.running !== null} />}
        <div className="flex min-h-0 min-w-0 flex-1 flex-col">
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
              title={thread?.title ?? tr('conversation.conversation')}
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
              entries={told}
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
              emptyText={thread?.agent_role === 'ui_ux' ? tr('conversation.askTheDesignerAboutTheseScreens') : undefined}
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
          {asked[0] !== undefined && <QuestionDock key={asked[0].id} entry={asked[0]} left={asked.length}
            onRefused={id => setRefused(now => new Set(now).add(id))} />}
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
            stopped={c.running === null ? c.operations?.[0] ?? null : null}
            heard={{
              op: c.replyOperationId,
              text: c.reply === null ? '' : c.reply.cuts.map(cut => cut.text).join('') + c.reply.tail,
              done: c.running === null || c.reply?.live === false,
            }}
            pointed={roleId === 'planner' ? pointed : null}
            inputRef={messageBox}
            // A task clicked while a different chip is being dismissed stays selected.
            onPointed={(done) => setPointed((now) => (now === done ? null : now))}
          />
        </div>
        <PanelContent id="details">
          <SessionDetails threadId={threadId} facts={facts} directory={project?.directory} context={c.context} limits={limits}
            edits={edits} tasks={c.stream.tasks} subagents={live}
            onOpenChanges={() => openPanel('changes')} onOpenSubagent={openAgent} />
        </PanelContent>
        <PanelContent id="changes"><SessionEdits edits={edits} /></PanelContent>
        <PanelContent id="subagent">{agentCard !== null && <SubagentPanel key={agentCard.id} card={agentCard} />}</PanelContent>
        <PanelContent id="record">
          {recordOf !== null && recordState != null && <ContextRecordPanel operationId={recordOf} state={recordState} />}
        </PanelContent>
      </div>
    </QuoteArea>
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
