import { partOf } from '@/api/task-label'
import { refreshDesignScope } from '@/api/design-targets'
import type { QueryClient } from '@tanstack/react-query'
import { invalidateWorkflows, invalidateProjectWorkflows, invalidatePlanProgress } from '@/api/workflows'
import { invalidateDesign } from '@/api/design'
import { invalidateAgreements, invalidateAgreementVersions } from '@/api/agreements'
import { invalidateProjects } from '@/api/projects'
import { invalidateEntries, invalidateOperations, invalidateThreadLists, syncLoadedHead } from '@/api/threads'
import { invalidatePermissions } from '@/api/permissions'
import { groupKeys } from '@/api/groups'
import { invalidateLessons } from '@/api/lessons'
import { invalidateAttemptReads, invalidateExecutorChoices, invalidatePlanUsage, invalidateProjectExecutions, invalidateRecheck, invalidateTaskRun, invalidateWaitingChecks } from '@/api/runs'
import { invalidateProjectBoard } from '@/api/project-board'
import { invalidateElementRevisions, invalidateProjectState } from '@/api/project-state'
import { invalidateMockups } from '@/api/mockups'
import { invalidateRecent } from '@/api/recent'
import { invalidateStanding } from '@/api/standing'
import { invalidateWorkModes } from '@/api/work-modes'
import { askWorksAgain, invalidateWork } from '@/api/works'
import type { DurableEvent } from './frames'
import { subscribeProjectStream, subscribeThreadStream, type StreamSubscriber } from './thread-registry'

type RefreshTarget =
  | { kind: 'design-scope'; projectId: string; threadId?: string; entryId?: string }
  | { kind: 'entry-appended'; threadId: string; ordinal: number }
  | { kind: 'workflows' | 'projects' | 'thread-lists' | 'permissions' | 'groups' | 'executor-choices' | 'standing' | 'works' }
  | { kind: 'design' | 'agreements' | 'agreement-versions' | 'project-workflows'; projectId: string }
  | { kind: 'project-state' | 'project-board' | 'waiting-checks' | 'project-executions' | 'mockups' | 'work-modes' | 'lessons'; projectId: string }
  | { kind: 'work'; projectId: string; workId: string }
  | { kind: 'element-revisions'; projectId: string; elementId: string }
  | { kind: 'entries' | 'operations'; threadId: string }
  | { kind: 'group'; groupId: string }
  | { kind: 'task-progress'; workflowId: string; version: number; task: number }
  | { kind: 'attempt-reads'; attemptId: string }
  | { kind: 'recheck'; workflowId: string; recheckId: string }

type RefreshEvent = DurableEvent & { projectId?: string }

const PLAN_EVENTS = new Set(['WorkflowDraftStarted', 'WorkflowEdited', 'WorkflowFrozen', 'PlanArchived', 'PlanUnarchived'])
const DESIGN_EVENTS = new Set([
  'ProjectDesignChanged', 'ProjectStandardsSaved', 'VisionProposed', 'MapProposed',
  'RoadmapProposed', 'RoadmapApproved', 'DecisionProposed', 'DecisionAccepted',
  'VisionProposalDeclined', 'MapProposalDeclined', 'RoadmapProposalDeclined', 'DecisionDeclined',
  'ProposalWithdrawn', 'DesignElementChanged', 'IdentityChanged', 'MockupApproved',
])
const STATE_EVENTS = new Set([...PLAN_EVENTS, 'DesignElementChanged', 'CodeRecordChanged', 'TaskProgressChanged', 'TaskSplitChanged', 'ProjectDesignChanged', 'MapProposed', 'RoadmapProposed', 'RoadmapApproved'])
const REACH_EVENTS = new Set(['PlanDependenciesChanged', 'ProjectLinked', 'ProjectUnlinked', 'ProjectRemoved'])

/** Identifiers come from the delivery scope or event payload, never cache state. */
export function classifyRefresh(event: RefreshEvent): RefreshTarget[] {
  const payload = event.payload
  const projectId = event.projectId ?? (typeof payload === 'object' && payload !== null &&
    'project_id' in payload && typeof payload.project_id === 'string' ? payload.project_id : undefined)
  const targets: RefreshTarget[] = []
  if (PLAN_EVENTS.has(event.kind)) {
    targets.push({ kind: 'workflows' })
    if (projectId !== undefined) targets.push({ kind: 'design', projectId }, { kind: 'agreement-versions', projectId })
  }
  if (projectId !== undefined) {
    if (event.kind === 'DesignTargetsChanged' || event.kind === 'DesignTargetSuggestionResolved') {
      const threadId = event.threadId ?? (typeof payload === 'object' && payload !== null &&
        'thread_id' in payload && typeof payload.thread_id === 'string' ? payload.thread_id : undefined)
      const entryId = typeof payload === 'object' && payload !== null &&
        'entry_id' in payload && typeof payload.entry_id === 'string' ? payload.entry_id : undefined
      targets.push({ kind: 'design-scope', projectId, threadId, entryId })
    }
    if (DESIGN_EVENTS.has(event.kind)) targets.push({ kind: 'design', projectId })
    // A saved outcome or part link changes what a plan read says it serves.
    if (event.kind === 'ProjectDesignChanged' && !targets.some(t => t.kind === 'workflows')) targets.push({ kind: 'workflows' })
    if (event.kind === 'AgreementChanged') targets.push({ kind: 'agreements', projectId })
    if (REACH_EVENTS.has(event.kind)) targets.push({ kind: 'project-workflows', projectId })
    if (STATE_EVENTS.has(event.kind)) targets.push({ kind: 'project-state', projectId })
    if (event.kind === 'MockupSaved' || event.kind === 'MockupApproved') targets.push({ kind: 'mockups', projectId })
    if (event.kind === 'TaskProgressChanged') targets.push({ kind: 'project-executions', projectId })
    if (event.kind === 'TaskProgressChanged' || event.kind === 'RecheckStarted' || event.kind === 'RecheckFinished') {
      targets.push({ kind: 'waiting-checks', projectId })
    }
    if (event.kind === 'WorkSettingsChanged') targets.push({ kind: 'work-modes', projectId })
    if (event.kind === 'LessonsChanged') targets.push({ kind: 'lessons', projectId })
    if (event.kind === 'WorkspaceChanged' && typeof payload === 'object' && payload !== null &&
        'workspace_id' in payload && typeof payload.workspace_id === 'string') {
      targets.push({ kind: 'work', projectId, workId: payload.workspace_id })
    }
    if (event.kind === 'DesignElementChanged' && typeof payload === 'object' && payload !== null &&
        'element_id' in payload && typeof payload.element_id === 'string') {
      targets.push({ kind: 'element-revisions', projectId, elementId: payload.element_id })
    }
  }
  if (event.kind === 'TaskSplitChanged' || event.kind === 'TaskTierChosen') targets.push({ kind: 'workflows' })
  if ((event.kind === 'TaskProgressChanged' || event.kind === 'TaskSplitChanged') && typeof payload === 'object' && payload !== null &&
      'workflow_id' in payload && typeof payload.workflow_id === 'string' &&
      'version' in payload && typeof payload.version === 'number' &&
      'task' in payload && typeof payload.task === 'number') {
    targets.push({ kind: 'task-progress', workflowId: payload.workflow_id, version: payload.version, task: payload.task })
    // A divided task waits for its parts and closes after them.
    const part = partOf(payload.task)
    if (part !== null) targets.push({ kind: 'task-progress', workflowId: payload.workflow_id, version: payload.version, task: part.task })
  }
  if (event.kind === 'TaskProgressChanged' && typeof payload === 'object' && payload !== null &&
      'attempt_id' in payload && typeof payload.attempt_id === 'string') {
    targets.push({ kind: 'attempt-reads', attemptId: payload.attempt_id })
  }
  if ((event.kind === 'RecheckStarted' || event.kind === 'RecheckFinished') && typeof payload === 'object' && payload !== null &&
      'workflow_id' in payload && typeof payload.workflow_id === 'string' &&
      'recheck_id' in payload && typeof payload.recheck_id === 'string') {
    targets.push({ kind: 'recheck', workflowId: payload.workflow_id, recheckId: payload.recheck_id })
  }
  if (event.kind === 'ProjectRemoved') targets.push({ kind: 'projects' })
  if (event.kind === 'TaskExecutorChosen' && projectId !== undefined) targets.push({ kind: 'executor-choices' })
  if (event.kind === 'PermissionsChanged' && projectId !== undefined) targets.push({ kind: 'permissions' })
  if (event.kind === 'MessageAdded' && typeof payload === 'object' && payload !== null &&
      'group_id' in payload && typeof payload.group_id === 'string') {
    targets.push({ kind: 'group', groupId: payload.group_id }, { kind: 'groups' })
  }
  if (event.threadId !== null) {
    // Which operation events end a turn is Core's lifecycle; every one refreshes rather than
    // the client keeping a copy of the terminal kinds.
    const operation = event.kind.startsWith('Operation')
    if (event.kind === 'ThreadEntryAppended') {
      // An announced ordinal is read as a delta; a malformed one is a check of the head.
      const ordinal = typeof payload === 'object' && payload !== null && 'ordinal' in payload ? payload.ordinal : undefined
      targets.push(typeof ordinal === 'number' && Number.isSafeInteger(ordinal) && ordinal >= 0
        ? { kind: 'entry-appended', threadId: event.threadId, ordinal }
        : { kind: 'entries', threadId: event.threadId })
    } else if (operation) targets.push({ kind: 'entries', threadId: event.threadId })
    if (operation) targets.push({ kind: 'operations', threadId: event.threadId })
  }
  // A project tail has no thread scope, so these refresh the lists whatever the scope.
  if (event.kind === 'ThreadRetitled' || event.kind === 'ThreadRemoved' || event.kind.startsWith('Operation')) targets.push({ kind: 'thread-lists' })
  if (event.kind === 'ThreadEntryAppended' && typeof payload === 'object' && payload !== null &&
      'kind' in payload && (payload.kind === 'AgentMessage' || payload.kind === 'DesignHandoff')) targets.push({ kind: 'thread-lists' })
  return targets
}

export function dispatchRefresh(client: QueryClient, targets: readonly RefreshTarget[]): void {
  for (const target of targets) {
    switch (target.kind) {
      case 'workflows': invalidateWorkflows(client); break
      case 'project-workflows': invalidateProjectWorkflows(client, target.projectId); break
      case 'design': invalidateDesign(client, target.projectId); break
      case 'agreements': invalidateAgreements(client, target.projectId); break
      case 'agreement-versions': invalidateAgreementVersions(client, target.projectId); break
      case 'projects': invalidateProjects(client); break
      case 'permissions': void invalidatePermissions(client); break
      case 'executor-choices': void invalidateExecutorChoices(client); break
      case 'groups': void client.invalidateQueries({ queryKey: groupKeys.list }); break
      case 'group':
        void client.invalidateQueries({ queryKey: groupKeys.detail(target.groupId) })
        void client.invalidateQueries({ queryKey: groupKeys.messages(target.groupId) })
        break
      case 'project-state':
        invalidateProjectState(client, target.projectId)
        void refreshDesignScope(client, target.projectId)
        break
      case 'project-board': void invalidateProjectBoard(client, target.projectId); break
      case 'design-scope':
        void refreshDesignScope(client, target.projectId, target.threadId, target.entryId)
        break
      case 'mockups': void invalidateMockups(client, target.projectId); break
      case 'standing':
        void invalidateStanding(client)
        void invalidateRecent(client)
        break
      case 'project-executions': invalidateProjectExecutions(client, target.projectId); break
      case 'works': void askWorksAgain(client); break
      case 'work': invalidateWork(client, target.projectId, target.workId); break
      case 'work-modes': void invalidateWorkModes(client, target.projectId); break
      case 'lessons': void invalidateLessons(client, target.projectId); break
      case 'element-revisions': invalidateElementRevisions(client, target.projectId, target.elementId); break
      case 'entries': invalidateEntries(client, target.threadId); break
      case 'entry-appended': void syncLoadedHead(client, target.threadId, target.ordinal); break
      case 'operations': invalidateOperations(client, target.threadId); break
      case 'thread-lists': invalidateThreadLists(client); break
      case 'recheck': invalidateRecheck(client, target.workflowId, target.recheckId); break
      case 'attempt-reads': invalidateAttemptReads(client, target.attemptId); break
      case 'waiting-checks': invalidateWaitingChecks(client, target.projectId); break
      case 'task-progress':
        invalidateTaskRun(client, target.workflowId, target.version, target.task)
        invalidatePlanProgress(client, target.workflowId, target.version)
        invalidatePlanUsage(client, target.workflowId, target.version)
        break
    }
  }
}

interface RefreshScope { projectId?: string; threadId?: string; plansOnly?: boolean }

function baseline(scope: RefreshScope): RefreshTarget[] {
  return scope.threadId === undefined
    ? [{ kind: 'agreements', projectId: scope.projectId! }, { kind: 'design', projectId: scope.projectId! }, { kind: 'project-workflows', projectId: scope.projectId! }, { kind: 'project-state', projectId: scope.projectId! }, { kind: 'project-board', projectId: scope.projectId! }, { kind: 'project-executions', projectId: scope.projectId! }, { kind: 'permissions' }, { kind: 'executor-choices' }, { kind: 'works' }, { kind: 'work-modes', projectId: scope.projectId! }, { kind: 'lessons', projectId: scope.projectId! }, { kind: 'standing' }]
    : scope.plansOnly ? [{ kind: 'workflows' }]
    : [{ kind: 'workflows' }, { kind: 'entries', threadId: scope.threadId }, { kind: 'operations', threadId: scope.threadId }]
}

/** Replayed notifications reconcile once at caught-up; transient UI listeners still see every event. */
function refreshSubscriber(client: QueryClient, current: () => RefreshScope): StreamSubscriber {
  const pending = new Map<string, RefreshTarget>()
  return {
    onDurable: (event, live) => {
      const scope = current()
      let targets = classifyRefresh({ ...event, projectId: scope.projectId, threadId: scope.threadId ?? null })
      const plan = targets.some(target => target.kind === 'workflows')
      if (scope.plansOnly && !plan) return
      if (scope.threadId !== undefined && !plan) {
        targets = targets.filter(target => target.kind === 'design-scope' || target.kind === 'entries' || target.kind === 'entry-appended' || target.kind === 'operations' || target.kind === 'thread-lists')
      }
      if (live) {
        dispatchRefresh(client, targets)
        // Which events move the standing is Core's to know: each one of a project's stream asks again,
        // and `askAgain` joins what comes close together. A replay is answered at caught-up.
        if (scope.threadId === undefined) dispatchRefresh(client, [{ kind: 'standing' }])
        // The board is made of the same facts and compares files besides: a line of a conversation moves none of it.
        if (scope.threadId === undefined && scope.projectId !== undefined && event.kind !== 'ThreadEntryAppended') {
          dispatchRefresh(client, [{ kind: 'project-board', projectId: scope.projectId }])
        }
      } else for (const target of targets) {
        // Project design and agreement notices must reach dirty editors during replay.
        if (scope.threadId === undefined && target.kind !== 'workflows' && target.kind !== 'project-workflows' &&
            target.kind !== 'project-state' && target.kind !== 'project-executions' && target.kind !== 'element-revisions' &&
            target.kind !== 'group' && target.kind !== 'groups' && target.kind !== 'executor-choices' && target.kind !== 'task-progress' && target.kind !== 'attempt-reads' && target.kind !== 'waiting-checks' && target.kind !== 'recheck' && target.kind !== 'work' && !PLAN_EVENTS.has(event.kind)) {
          dispatchRefresh(client, [target])
        } else {
          // A replayed append is read once, with the rest of the replay, at caught-up.
          const held: RefreshTarget = target.kind === 'entry-appended' ? { kind: 'entries', threadId: target.threadId } : target
          pending.set(JSON.stringify(held), held)
        }
      }
    },
    onCaughtUp: () => {
      const scope = current()
      if (!scope.plansOnly && scope.threadId && scope.projectId) void refreshDesignScope(client, scope.projectId, scope.threadId)
      const targets = new Map(baseline(scope).map(target => [JSON.stringify(target), target]))
      for (const [key, target] of pending) targets.set(key, target)
      dispatchRefresh(client, [...targets.values()])
      pending.clear()
    },
  }
}

interface SharedRefresh { members: RefreshScope[]; live: boolean; release: () => void }

// Many views watch one stream (every plan card of a conversation, every view of
// a project); refreshing per view would refetch the same queries once per view.
const refreshes = new WeakMap<QueryClient, Map<string, SharedRefresh>>()

function hold(
  client: QueryClient, key: string, member: RefreshScope,
  effective: (members: readonly RefreshScope[]) => RefreshScope,
  subscribe: (subscriber: StreamSubscriber) => () => void,
): () => void {
  let scope = refreshes.get(client)
  if (!scope) { scope = new Map(); refreshes.set(client, scope) }
  let shared = scope.get(key)
  if (shared) {
    const before = new Set(baseline(effective(shared.members)).map(target => JSON.stringify(target)))
    shared.members.push(member)
    // A live stream sends no caught-up to a joiner; only what it adds is unwatched so far.
    if (shared.live) {
      dispatchRefresh(client, baseline(effective(shared.members)).filter(target => !before.has(JSON.stringify(target))))
    }
  } else {
    const created: SharedRefresh = { members: [member], live: false, release: () => {} }
    const subscriber = refreshSubscriber(client, () => effective(created.members))
    scope.set(key, created)
    created.release = subscribe({ ...subscriber, onState: state => { created.live = state.connection === 'live' } })
    shared = created
  }
  const held = shared
  const map = scope
  let released = false
  return () => {
    if (released) return
    released = true
    held.members.splice(held.members.indexOf(member), 1)
    if (held.members.length === 0) {
      if (map.get(key) === held) map.delete(key)
      held.release()
    }
  }
}

/** Keeps a thread's views fresh while held; holders of one thread share one refresh. */
export function holdThreadRefresh(
  client: QueryClient, threadId: string, member: { projectId?: string; plansOnly?: boolean },
): () => void {
  return hold(client, `thread:${threadId}`, { ...member }, members => ({
    threadId,
    projectId: members.find(held => held.projectId !== undefined)?.projectId,
    plansOnly: members.every(held => held.plansOnly === true),
  }), subscriber => subscribeThreadStream(client, threadId, subscriber))
}

/** Keeps a project's views fresh while held; holders of one project share one refresh. */
export function holdProjectRefresh(client: QueryClient, projectId: string): () => void {
  return hold(client, `project:${projectId}`, {}, () => ({ projectId }),
    subscriber => subscribeProjectStream(client, projectId, subscriber))
}
