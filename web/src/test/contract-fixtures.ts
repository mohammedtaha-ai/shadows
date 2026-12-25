// One job: sample values of the daemon's contract, typed against
// `schema.d.ts`, so a contract change breaks the tests that use them at
// compile time rather than at run time. Test-only.
//
// The models, efforts and modes are made up, as the fake agent's are: no test
// of product behaviour depends on real Claude model names.

import type { HarnessInfo } from '@/api/harnesses'
import type { RoleCatalog } from '@/api/conversation-roles'
import type { Plan, PlanListing, PlanTask, PlanVersions, TaskProgress } from '@/api/workflows'
import type { Project } from '@/api/projects'
import type { Choice, SessionChoices } from '@/api/sessions'
import type { InvocationView, Operation, PlanningThread, ThreadEntry, ToolCallCard } from '@/api/threads'
import type { AnsweredItem, VisionProposal, WaitingItem } from '@/api/design'
import type { Attempt, AttemptChecks, CheckResult, Confirmation, PlanUsage } from '@/api/runs'

/** An executor's first try at T1, running in the project's folder. A test names only what it turns on. */
export const attemptFixture = (extra: Partial<Attempt> = {}): Attempt => ({
  id: 'a1', project_id: 'p1', workflow_id: 'w1', version: 1, task: 1, number: 1, thread_id: 't1', operation_id: null,
  harness: 'claude-code', model: 'fake-large', effort: null, mode: 'direct', mode_from: null, workspace_id: null, unseen: [],
  state: 'running', started_at: '2026-11-08T10:00:00Z', ended_at: null, commit: null, reason: null, report: null,
  not_verified: null, range: null, wrote_outside: [], saved: null, addition: null, origin: extra.addition == null ? 'start' : 'planner', ...extra,
})

export function attemptChecksFixture(state: Confirmation['state'] = 'none', checks: CheckResult[] = [],
  extra: Partial<Confirmation> = {}): AttemptChecks {
  return { confirmation: { state, head: null, waiting_for: null, checked_commit: null, ...extra }, checks }
}

export const planUsageFixture = (extra: Partial<PlanUsage> = {}): PlanUsage => ({
  tasks: [], total: { tokens: null, tool_calls: null }, partial: false, unknown: 0, ...extra,
})

const externalProposal = {
  id: 'external-proposal', thread_id: null, grant_id: 'g1', connection_id: 'c1',
  status: 'Pending', outdated: false, created_at: '2026-12-05T00:00:00Z', entry_ordinal: null, withdrawn_at: null,
} as const

export const waitingVision = {
  ...externalProposal, kind: 'vision', action: 'add', field: 'goals', text: 'Ship the terminal tool',
} satisfies WaitingItem

export const waitingMap = {
  ...externalProposal, id: 'map-proposal', kind: 'map', action: 'first', parts: [], waivers: [],
} satisfies WaitingItem

export const waitingRoadmap = {
  ...externalProposal, id: 'roadmap-proposal', kind: 'roadmap', action: 'first', outcomes: [],
} satisfies WaitingItem

export const waitingDecision = {
  kind: 'decision', id: 'D1', version: 2, project_id: 'p1', title: 'Choose SQLx', decision: 'Use SQLx',
  rationale: 'Checked queries', source: '', state: 'proposed', created_at: externalProposal.created_at,
  thread_id: null, grant_id: 'g1', connection_id: 'c1', entry_ordinal: null, withdrawn_at: null,
} satisfies WaitingItem

export const answeredExamples = [
  { outcome: 'approved', item: { ...waitingVision, status: 'Approved' } },
  { outcome: 'declined', item: { ...waitingMap, status: 'Declined' } },
  { outcome: 'outdated', item: { ...waitingRoadmap, outdated: true } },
  { outcome: 'superseded', item: { ...waitingDecision, version: 1 } },
] satisfies AnsweredItem[]

export function visionProposalEntry(id: string, proposal: VisionProposal): ThreadEntry {
  return { ...agentEntry(id, `Add goal: ${proposal.text ?? proposal.item_id}`),
    kind: 'VisionProposal', card: { ...proposal } }
}

/** One offered value; the label defaults to the id. */
export function choice(id: string, label = id): Choice {
  return { id, label, description: null, enabled: true, reason: null }
}

export const claudeHarness: HarnessInfo = {
  kind: 'claude-code',
  label: 'Claude Code',
  available: true,
  executor: true,
  reason: null,
  remembered: null,
  limits: null,
  modes: [
    {
      id: 'acceptEdits',
      label: 'Accept edits',
      description:
        'Claude Code edits, creates and deletes files in the project folder without asking. Other commands are refused.',
    },
    { id: 'auto', label: 'Auto', description: 'Claude Code decides on its own; nothing is asked.' },
  ],
  initial_mode: 'acceptEdits',
  unattended_mode: 'auto',
}

/** Core lists AYLUL with Claude Code's policy; it runs only when configured. */
export const aylulHarness: HarnessInfo = {
  ...claudeHarness,
  kind: 'aylul',
  label: 'AYLUL',
  executor: false,
  available: false,
  reason: 'Coming later',
}

/** Codex as Core lists it when Shadows started without `--codex`: its policy mode, and why it cannot run. */
export const codexHarness: HarnessInfo = {
  kind: 'codex',
  label: 'Codex',
  executor: true,
  available: false,
  reason: 'Start Shadows with --codex and --codex-home to use Codex',
  remembered: null,
  limits: null,
  modes: [
    {
      id: 'read-only',
      label: 'Read only',
      description: 'Codex reads files and uses Shadows planning tools. Filesystem writes are refused.',
    },
  ],
  initial_mode: 'read-only',
  unattended_mode: null,
}

export const fakeChoices: SessionChoices = {
  capabilities: { image: true, image_reason: null },
  models: [choice('fake-small'), choice('fake-large')],
  efforts: [choice('low'), choice('high'), choice('max')],
  modes: [choice('acceptEdits', 'Accept edits'), choice('auto', 'Auto')],
  current: { model: 'fake-large', mode: 'acceptEdits', effort: 'high' },
}

export function projectWithModes(modes: Record<string, string[]>): Project {
  return {
    id: 'p1',
    slug: 'demo',
    name: 'Demo',
    directory: 'C:\\work\\demo',
    created_at: '2026-09-24T00:00:00Z',
    allowed_modes: modes,
    assistant: false,
    planner_reads_claude_md: false,
    agent_tools: 'full',
  }
}

export const projectFixture: Project = projectWithModes({ 'claude-code': ['acceptEdits', 'auto'] })

/** A project whose person holds its agents to a list: the access list shows only there. */
export const heldProject: Project = { ...projectFixture, agent_tools: 'focused' }

export const threadFixture: PlanningThread = {
  agent_role: 'planner',
  design_origin: null,
  targets: [],
  scope_revision: null,
  profile: null,
  id: 't1',
  project_id: 'p1',
  title: 'Conversation 1',
  status: 'Open',
  created_at: '2026-09-24T00:00:00Z',
  harness: 'claude-code',
  forked_from_thread: null,
  removed_at: null,
}

export const conversationRolesFixture: RoleCatalog = {
  default_role: 'planner',
  roles: [
    { id: 'planner', label: 'Planner', icon_key: 'layers', tone: 'violet', entry_modes: ['standalone'],
      harnesses: ['claude-code', 'codex'].map(kind => ({ kind, entry_mode: 'standalone', available: true })) },
    { id: 'ui_ux', label: 'UI/UX Designer', icon_key: 'petals', tone: 'rose', entry_modes: ['standalone', 'linked'],
      harnesses: ['claude-code', 'codex'].flatMap(kind => [
        { kind, entry_mode: 'standalone' as const, available: true },
        { kind, entry_mode: 'linked' as const, available: kind === 'codex' },
      ]) },
  ],
}

export const invocationFixture: InvocationView = {
  harness_kind: 'claude-code',
  harness_version: '0.0.0-fake',
  agent_version: '0.0.0-fake',
  requested_model: 'fake-large',
  requested_mode: 'acceptEdits',
  requested_effort: 'high',
  observed_model: 'fake-large',
  context_used: null,
  context_window: null,
  planning_context: null,
}

function operation(status_kind: string, invocation: InvocationView | null): Operation {
  return {
    id: 'op1',
    kind: 'PlannerTurn',
    status_kind,
    seq: 1,
    thread_id: 't1',
    runtime_instance_id: 'r1',
    created_at: '2026-09-24T00:00:00Z',
    invocation,
    limit: null,
    stop_cause: null,
  }
}

/** Turn `op1`, completed, with the invocation it recorded. */
export function completedOperation(invocation: InvocationView | null): Operation {
  return operation('Completed', invocation)
}

/** Turn `op1`, still running. */
export function runningOperation(): Operation {
  return operation('Running', invocationFixture)
}

let ordinal = 0

/** An entry of any kind, written by turn `op1` unless `operationId` says otherwise. */
export function entryOfKind(
  id: string,
  kind: ThreadEntry['kind'],
  body: string,
  operationId: string | null = 'op1',
): ThreadEntry {
  ordinal += 1
  return {
    id,
    thread_id: 't1',
    ordinal,
    kind,
    author: { kind: kind === 'UserMessage' ? 'User' : 'Agent', id: 'local' },
    body,
    refs: [],
    attachments: [],
    card: null,
    created_at: '2026-09-24T00:00:00Z',
    operation_id: operationId,
  }
}

export const userEntry = (id: string, body: string) => entryOfKind(id, 'UserMessage', body)
export const agentEntry = (id: string, body: string) => entryOfKind(id, 'AgentMessage', body)
/** The body carries the tool title for conversation rendering. */
export const toolEntry = (id: string, title: string) => entryOfKind(id, 'ToolCall', title)
/** A finished read of `a.ts`, a second long; `extra` changes what a test needs. */
export const toolCardFixture = (extra: Partial<ToolCallCard> = {}): ToolCallCard => ({
  id: 'call-1',
  tool: 'Read',
  kind: 'read',
  status: 'completed',
  target: 'a.ts',
  lines: null,
  added: null,
  removed: null,
  diff: null,
  error: null,
  started_at: '2026-10-31T10:00:00Z',
  finished_at: '2026-10-31T10:00:01Z',
  ...extra,
})
/** A tool call entry whose `card` is a tool card; the body carries the title. */
export const toolCardEntry = (id: string, title: string, card: ToolCallCard, op = 'op1') => ({
  ...entryOfKind(id, 'ToolCall', title, op),
  card,
})
/** The body carries the title while `card` carries the structured subagent data. */
export const subagentEntry = (id: string, card: { title: string } & Record<string, unknown>) => ({
  ...entryOfKind(id, 'Subagent', card.title),
  card,
})

/** Task `T{number}` of a plan, with one acceptance item. */
export function planTask(number: number, title: string, extra: Partial<PlanTask> = {}): PlanTask {
  return {
    id: `task-${number}`,
    number,
    title,
    goal: `The goal of ${title}`,
    reads: [],
    writes: [],
    acceptance: [{ number: 1, text: `${title} works` }],
    ...extra,
  }
}

/** Plan version `w1` of thread `t1`: a Draft of two tasks, T2 needing T1. */
export function planFixture(extra: Partial<Plan> = {}): Plan {
  return {
    id: 'w1',
    plan_id: 'plan1',
    plan_state: 'Active',
    project_id: 'p1',
    written_by: {
      kind: 'planner',
      thread_id: 't1',
      thread_title: 'Login',
      thread_removed: false,
      model: null,
      harness: null,
    },
    change_reason: null,
    title: 'Login flow',
    goal: 'People can sign in',
    state: 'Draft',
    version: 1,
    revision: 3,
    created_at: '2026-09-25T00:00:00Z',
    frozen_at: null,
    previous: null,
    next: null,
    blockers: [],
    last_edit: null,
    tasks: [planTask(1, 'Schema'), planTask(2, 'Login screen')],
    links: [{ task: 2, after: 1, kind: 'needs', label: 'the users table', waiting_items: [] }],
    ...extra,
  }
}

/** One task's progress: not done and no attempt unless `extra` says otherwise. */
export function taskProgress(task: number, extra: Partial<TaskProgress> = {}): TaskProgress {
  return { task, done: false, done_at: null, done_by: null, stands_over: null, no_longer_holds: false, state: null, ...extra }
}

export function planListing(plan: Plan): PlanListing {
  return {
    id: plan.id,
    plan_id: plan.plan_id,
    plan_state: plan.plan_state,
    title: plan.title,
    state: plan.state,
    version: plan.version,
    updated_at: plan.created_at,
  }
}

export function planVersionsFixture(plan: Plan, versions?: PlanVersions['versions']): PlanVersions {
  return {
    plan_id: plan.plan_id,
    project_id: plan.project_id,
    state: plan.plan_state,
    archived_at: plan.plan_state === 'Archived' ? '2026-10-01T00:00:00Z' : null,
    versions:
      versions && versions.length > 0
        ? versions
        : [
            {
              workflow_id: plan.id,
              version: plan.version,
              state: plan.state,
              title: plan.title,
              written_by: plan.written_by,
              change_reason: plan.change_reason,
              created_at: plan.created_at,
            },
          ],
  }
}

/** Use the daemon-written body so plan card fixtures match durable entries. */
export function planViewEntry(
  id: string,
  body: string,
  workflowId: string,
  taskId?: string,
): ThreadEntry {
  const entry = entryOfKind(id, 'PlanView', body)
  const refs: ThreadEntry['refs'] = [{ Workflow: workflowId }]
  if (taskId !== undefined) refs.push({ Task: taskId })
  return { ...entry, refs }
}
