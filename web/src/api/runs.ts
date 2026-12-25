import { queryOptions, type QueryClient } from '@tanstack/react-query'
import { writeSaved } from './saved-answer'
import type { components } from './schema'
import { client, DAEMON_URL, unwrap, ApiError } from './transport'
import { retryLost } from './error'
import type { Plan } from './workflows'

export type TaskRun = components['schemas']['TaskRun']
export type ExecutorChoice = components['schemas']['ExecutorChoice']
export type ExecutorInput = components['schemas']['ExecutorInput']
export type Attempt = components['schemas']['Attempt']
export type AttemptState = components['schemas']['AttemptState']
export type ProjectExecution = components['schemas']['ProjectExecution']
type FileDiff = components['schemas']['FileDiff']
export type AttemptChanges = components['schemas']['AttemptChanges']
export type AttemptFile = components['schemas']['AttemptFile']
export type AttemptNotice = components['schemas']['AttemptNotice']
export type AgentReplyNotice = components['schemas']['AgentReplyNotice']
export type RecheckNotice = components['schemas']['RecheckNotice']
export type RecheckFailure = components['schemas']['RecheckFailure']
export type RecheckRow = components['schemas']['RecheckRow']
export type WorkCare = components['schemas']['WorkCare']
export type CheckOutcome = components['schemas']['CheckOutcome']
export type LastRecheck = components['schemas']['LastRecheck']
export type AgentNotice = AttemptNotice | AgentReplyNotice
export type CheckResult = components['schemas']['CheckResult']
export type CheckWitness = components['schemas']['CheckWitness']
export type AttemptChecks = components['schemas']['AttemptChecks']
export type Confirmation = components['schemas']['AttemptConfirmation']
export type AttemptRange = components['schemas']['AttemptRange']
export type DoneBy = components['schemas']['DoneBy']
export type StandsOver = components['schemas']['StandsOver']
export type AttemptUsage = components['schemas']['AttemptUsage']
export type PlanUsage = components['schemas']['PlanUsage']
export type Spent = components['schemas']['Spent']
export type DiffHunk = components['schemas']['DiffHunk']
export type SplitPart = components['schemas']['SplitPart']
export type SplitProposal = components['schemas']['SplitProposal']
export type ClosingRun = components['schemas']['ClosingRun']
export type Need = components['schemas']['Need']
export type AttemptBrief = components['schemas']['AttemptBrief']
export type TaskConflict = components['schemas']['TaskConflict']
export type ConflictEvidence = components['schemas']['ConflictEvidence']
export type ConsumerRef = components['schemas']['ConsumerRef']
type RunRefusal = components['schemas']['RunRefusal']
/** The attempt a refused Start waits for: its agent works, it is ending, or its result waits to be judged. */
export interface HeldBy { workflow_id: string; version: number; task: number; why: 'working' | 'ending' | 'unjudged' }

/** The attempt Core names where a refusal, or a task's own `start` answer, waits for one. */
export function heldBy(answer: object): HeldBy | null {
  return (answer as { held_by?: HeldBy | null }).held_by ?? null
}

/** Whole paths an agent's own edits changed outside the folder it worked in: on an attempt, and on a row of the standing.
 * What a command it ran wrote is not known. */
export function wroteOutside(row: { wrote_outside?: readonly string[] }): readonly string[] {
  return row.wrote_outside ?? []
}

/** Files of a task that lie outside the project's folder: what an attempt changed there and never committed. */
export interface SetAside {
  attempt_id: string
  number: number
  files: string[]
  saved_at: string
  /** Those that cannot go back as things stand; while there is one, none does. */
  clash: components['schemas']['SavedClash'][]
}

/** What of the task lies aside now, on a done task too. */
export function setAsideOf(run: TaskRun): SetAside | null {
  return (run as { set_aside?: SetAside | null }).set_aside ?? null
}

/** Whether a question to a task's agent has no reply because the person stopped the agent. */
export function stoppedByPerson(card: AgentReplyNotice): boolean {
  return (card as { stopped?: boolean }).stopped === true
}

/** Its tests are the work's own and pass without the work too, so it ran them and still proves nothing. */
export function hollow({ witness }: CheckResult): boolean {
  return witness?.said === 'passes_without' && witness.tests.length > 0
}

const runKeys = {
  all: () => ['runs'] as const,
  tasks: () => ['runs', 'task'] as const,
  split: (workflowId: string, version: number, task: number, count: number | null) => ['runs', 'split', workflowId, version, task, count],
  task: (workflowId: string, version: number, task: number) => ['runs', 'task', workflowId, version, task],
  /** Under the task's own key: what says that the task moved asks for this again too. */
  care: (workflowId: string, version: number, task: number) => ['runs', 'task', workflowId, version, task, 'care'] as const,
  usage: (workflowId: string, version: number) => ['runs', 'usage', workflowId, version] as const,
  attempts: (workflowId: string, version: number, task: number) => ['runs', 'attempts', workflowId, version, task],
  projectExecutions: (projectId: string) => ['runs', 'project-executions', projectId] as const,
  changes: (attemptId: string) => ['runs', 'changes', attemptId] as const,
  diff: (attemptId: string) => ['runs', 'diff', attemptId],
  file: (attemptId: string, path: string) => ['runs', 'file', attemptId, path],
  brief: (attemptId: string) => ['runs', 'brief', attemptId],
  conflict: (attemptId: string) => ['runs', 'conflict', attemptId],
  checks: () => ['runs', 'checks'] as const,
  attemptChecks: (attemptId: string) => ['runs', 'checks', attemptId] as const,
  recheck: (workflowId: string) => ['runs', 'recheck', workflowId],
  recheckRows: (recheckId: string) => ['runs', 'recheck-rows', recheckId],
}

/** A task's run state: its marks, latest attempt, needs and whether Start may run. */
export function taskRunQuery(workflowId: string, version: number, task: number) {
  return queryOptions({
    queryKey: runKeys.task(workflowId, version, task),
    queryFn: () => getTaskRun(workflowId, version, task),
    retry: retryLost,
  })
}

/** How much care the task asks for with what its work really changed. Core compares the files each time, so it is asked
 * on opening the page and when the task moves, never on a clock. */
export function workCareQuery(workflowId: string, version: number, task: number) {
  return queryOptions({
    queryKey: runKeys.care(workflowId, version, task),
    queryFn: () => unwrap(client.GET('/api/workflows/{workflow}/versions/{version}/tasks/{task}/care', {
      params: { path: { workflow: workflowId, version, task } },
    })),
    retry: retryLost,
    refetchOnMount: 'always',
  })
}

/** Whether the task waits for the Planner's judgment: its latest attempt is committed, the task is not marked done and Core
 * still refuses Start as busy. A task stopped on the Planner's cap is committed and not done but may be started, so it does not wait. */
export function awaitingJudgment(run: TaskRun): boolean {
  return run.latest !== null && run.latest.state === 'committed' && !run.done && run.start.code === 'task_busy'
}

/** Core frees Start when the latest committed addition stops on the Planner's cap. */
export function stoppedOnAdditionCap(run: TaskRun): boolean {
  return run.latest !== null && run.latest.state === 'committed' && run.latest.origin === 'planner' && run.latest.addition !== null && !run.done && run.start.allowed
}

/** Whether the latest attempt ended without a commit and Core still refuses Start as busy: it is setting the attempt's files aside. */
export function attemptFinishing(run: TaskRun): boolean {
  return run.latest !== null && run.latest.state !== 'running' && run.latest.state !== 'committed' && run.start.code === 'task_busy'
}

/** The task's attempts, newest first; TaskProgressChanged on the project stream refreshes it. */
export function attemptsQuery(workflowId: string, version: number, task: number) {
  return queryOptions({
    queryKey: runKeys.attempts(workflowId, version, task),
    queryFn: () => listAttempts(workflowId, version, task),
    retry: retryLost,
  })
}

/** The project's recorded running and recent executions. */
export function projectExecutionsQuery(projectId: string) {
  return queryOptions({
    queryKey: runKeys.projectExecutions(projectId),
    queryFn: () => unwrap(client.GET('/api/projects/{id}/executions', {
      params: { path: { id: projectId } },
    })),
    retry: retryLost,
  })
}

export function invalidateProjectExecutions(client: QueryClient, projectId: string): void {
  void client.invalidateQueries({ queryKey: runKeys.projectExecutions(projectId), exact: true })
}

/** Core's usage for a plan version, shared by its header and each Report tab. */
export function planUsageQuery(workflowId: string, version: number) {
  return queryOptions({
    queryKey: runKeys.usage(workflowId, version),
    queryFn: () => unwrap(client.GET('/api/workflows/{workflow}/versions/{version}/usage', {
      params: { path: { workflow: workflowId, version } },
    })),
    retry: retryLost,
  })
}

export function attemptChangesQuery(attemptId: string, running: boolean) {
  return queryOptions({
    queryKey: runKeys.changes(attemptId),
    queryFn: () => unwrap(client.GET('/api/attempts/{id}/changes', {
      params: { path: { id: attemptId } },
    })).catch((error: unknown) => { throw withRefusalReason(error) }),
    retry: retryLost,
    refetchInterval: running ? 10_000 : false,
    refetchIntervalInBackground: false,
  })
}

export function attemptDiffQuery(attemptId: string) {
  return queryOptions({ queryKey: runKeys.diff(attemptId), queryFn: () => getAttemptDiff(attemptId) })
}

/** The project's newest recheck batch, or null when it has had none; RecheckStarted and RecheckFinished on the
 * project stream refresh it. */
export function lastRecheckQuery(workflowId: string) {
  return queryOptions({
    queryKey: runKeys.recheck(workflowId),
    queryFn: () => unwrap(client.GET('/api/workflows/{workflow}/recheck', { params: { path: { workflow: workflowId } } })),
    retry: retryLost,
  })
}

/** One recheck batch's rows in Core's order, with the stored output of each finished row. */
export function recheckRowsQuery(recheckId: string) {
  return queryOptions({
    queryKey: runKeys.recheckRows(recheckId),
    queryFn: () => unwrap(client.GET('/api/rechecks/{recheck}', { params: { path: { recheck: recheckId } } })),
    retry: retryLost,
  })
}

/** The address of a batch's live output; `EventSource` in `stream/` owns the connection. */
export function recheckOutputUrl(recheckId: string): string {
  return new URL(`/api/rechecks/${encodeURIComponent(recheckId)}/output`, DAEMON_URL).toString()
}

/** Asks Core to rerun the checks of the project's done tasks; it answers at once and runs in the background. */
export function recheckProject(workflowId: string, commandId: string) {
  return unwrap(client.POST('/api/workflows/{workflow}/recheck', {
    params: { path: { workflow: workflowId } },
    body: { command_id: commandId },
  }))
}

/** An attempt's check results; TaskProgressChanged on the project stream refreshes them. */
export function attemptChecksQuery(id: string, projectId: string) {
  return queryOptions({
    queryKey: [...runKeys.attemptChecks(id), projectId] as const,
    queryFn: () => unwrap(client.GET('/api/attempts/{id}/checks', { params: { path: { id } } })),
    retry: retryLost,
  })
}

/** What one tool call of the attempt ran and returned, read from its executor's transcript. */
export function attemptToolCallQuery(attemptId: string, call: string) {
  return queryOptions({
    queryKey: [...runKeys.all(), 'tool', attemptId, call],
    queryFn: () => unwrap(client.GET('/api/attempts/{id}/tools/{call}', { params: { path: { id: attemptId, call } } })),
    staleTime: Infinity,
  })
}

export function attemptFileQuery(attemptId: string, path: string) {
  return queryOptions({ queryKey: runKeys.file(attemptId, path), queryFn: () => getAttemptFile(attemptId, path) })
}

/** The context the attempt received, as Core saved it. An attempt from before contexts were saved answers
 * context_not_recorded, which is a final answer and not read again. */
export function attemptBriefQuery(id: string) {
  return queryOptions({
    queryKey: runKeys.brief(id),
    queryFn: () => unwrap(client.GET('/api/attempts/{id}/brief', { params: { path: { id } } })),
    retry: retryLost,
  })
}

/** The contract conflict the executor reported, or null; TaskProgressChanged on the project stream refreshes it. */
export function attemptConflictQuery(id: string) {
  return queryOptions({
    queryKey: runKeys.conflict(id),
    queryFn: () => unwrap(client.GET('/api/attempts/{id}/conflict', { params: { path: { id } } })),
    retry: retryLost,
  })
}

/** Whether Core refused a brief read because the attempt began before contexts were saved. */
export function contextNotRecorded(error: unknown): boolean {
  return refusedAs(error, 'context_not_recorded')
}

/** Whether Core refused a Start, or putting files back, because the saved files clash with the folder; the task's own answer lists them. */
export function refusedByClash(error: unknown): boolean {
  return refusedAs(error, 'saved_clash')
}

function refusedAs(error: unknown, code: string): boolean {
  if (!(error instanceof ApiError) || error.problem.kind !== 'http') return false
  try {
    return (JSON.parse(error.problem.body) as Partial<RunRefusal>).code === code
  } catch { return false }
}

export function saveTaskRunAnswer(queryClient: QueryClient, workflowId: string, version: number, task: number, run: TaskRun) {
  return writeSaved(queryClient, runKeys.task(workflowId, version, task), run)
}

export function invalidateRuns(queryClient: QueryClient): void {
  void queryClient.invalidateQueries({ queryKey: runKeys.all() })
}

/** One task's run and attempt list, as TaskProgressChanged names them. */
export function invalidateTaskRun(queryClient: QueryClient, workflowId: string, version: number, task: number): void {
  void queryClient.invalidateQueries({ queryKey: runKeys.task(workflowId, version, task) })
  void queryClient.invalidateQueries({ queryKey: runKeys.attempts(workflowId, version, task) })
}

export function invalidatePlanUsage(queryClient: QueryClient, workflowId: string, version: number): void {
  void queryClient.invalidateQueries({ queryKey: runKeys.usage(workflowId, version) })
}

/** One attempt's check results and conflict, as TaskProgressChanged names the attempt. */
export function invalidateAttemptReads(queryClient: QueryClient, attemptId: string): void {
  void queryClient.invalidateQueries({ queryKey: runKeys.attemptChecks(attemptId) })
  void queryClient.invalidateQueries({ queryKey: runKeys.changes(attemptId) })
  void queryClient.invalidateQueries({ queryKey: runKeys.conflict(attemptId) })
}

/** A different attempt or recheck may have changed what a confirmation waits for. */
export function invalidateWaitingChecks(queryClient: QueryClient, projectId: string): void {
  void queryClient.invalidateQueries({
    queryKey: runKeys.checks(),
    predicate: ({ queryKey, state }) => queryKey[3] === projectId &&
      (state.data as AttemptChecks | undefined)?.confirmation.state === 'waiting',
  })
}

/** A finished row, a batch's start or its end refreshes that workflow's newest-batch read and that batch's rows, nothing else. */
export function invalidateRecheck(queryClient: QueryClient, workflowId: string, recheckId: string): void {
  void queryClient.invalidateQueries({ queryKey: runKeys.recheck(workflowId) })
  void queryClient.invalidateQueries({ queryKey: runKeys.recheckRows(recheckId) })
}

export function invalidateExecutorChoices(queryClient: QueryClient): Promise<void> {
  return queryClient.invalidateQueries({ queryKey: runKeys.tasks() })
}

function getTaskRun(workflowId: string, version: number, task: number): Promise<TaskRun> {
  return unwrap(client.GET('/api/workflows/{workflow}/versions/{version}/tasks/{task}', {
    params: { path: { workflow: workflowId, version, task } },
  }))
}

/** The task's attempts, newest first. */
function listAttempts(workflowId: string, version: number, task: number): Promise<Attempt[]> {
  return unwrap(client.GET('/api/workflows/{workflow}/versions/{version}/tasks/{task}/attempts', {
    params: { path: { workflow: workflowId, version, task } },
  }))
}

/** Starts an attempt on the saved choice. */
export async function startAttempt(
  workflowId: string, version: number, task: number, commandId: string, withoutSaved = false,
): Promise<Attempt> {
  try {
    return await unwrap(client.POST('/api/workflows/{workflow}/versions/{version}/tasks/{task}/attempts', {
      params: { path: { workflow: workflowId, version, task } },
      body: { command_id: commandId, ...(withoutSaved ? { without_saved: true } : {}) },
    }))
  } catch (error) {
    throw withRefusalReason(error)
  }
}

export async function setTaskExecutor(
  workflowId: string, version: number, task: number, commandId: string, input: ExecutorInput,
): Promise<ExecutorChoice> {
  try {
    return await unwrap(client.PUT('/api/workflows/{workflow}/versions/{version}/tasks/{task}/executor', {
      params: { path: { workflow: workflowId, version, task } },
      body: { command_id: commandId, ...input },
    }))
  } catch (error) { throw withRefusalReason(error) }
}

export function stopAttempt(attemptId: string): Promise<Attempt> {
  return unwrap(client.POST('/api/attempts/{id}/stop', { params: { path: { id: attemptId } } }))
}

/** Puts the files set aside from the attempt back in the project's folder, all or none. Safe to send again. */
export async function putBackSaved(attemptId: string): Promise<Attempt> {
  // The generated paths do not hold this one yet; its request and answer are a stop's.
  const route = '/api/attempts/{id}/put-back' as '/api/attempts/{id}/stop'
  try {
    return await unwrap(client.POST(route, { params: { path: { id: attemptId } } }))
  } catch (error) { throw withRefusalReason(error) }
}

/** Marks the task done or not done. */
export async function markTaskDone(
  workflowId: string, version: number, task: number, commandId: string, done: boolean, reason?: string,
): Promise<TaskRun> {
  try {
    return await unwrap(client.PUT('/api/workflows/{workflow}/versions/{version}/tasks/{task}/done', {
      params: { path: { workflow: workflowId, version, task } },
      body: { command_id: commandId, done, reason },
    }))
  } catch (error) { throw withRefusalReason(error) }
}

/** Each file of the attempt's commit with its counts and patch. */
function getAttemptDiff(attemptId: string): Promise<FileDiff[]> {
  return unwrap(client.GET('/api/attempts/{id}/diff', { params: { path: { id: attemptId } } }))
}

/** One file as the attempt's commit holds it. */
function getAttemptFile(attemptId: string, path: string): Promise<AttemptFile> {
  return unwrap(client.GET('/api/attempts/{id}/files', { params: { path: { id: attemptId }, query: { path } } }))
}

/** A refused run answers `{ code, reason }`, which is not the daemon's usual
 * error body; the same error then says Core's reason. */
function withRefusalReason(error: unknown): unknown {
  if (!(error instanceof ApiError) || error.problem.kind !== 'http') return error
  try {
    const body = JSON.parse(error.problem.body) as Partial<RunRefusal>
    if (typeof body.reason === 'string') return new ApiError(error.problem, body.reason, { cause: error })
  } catch { /* not a refusal */ }
  return error
}

const splitPath = '/api/workflows/{workflow}/versions/{version}/tasks/{task}/split'

/** How Shadows would divide the task by rule into `count` parts, or into as many as fit. */
export function splitProposalQuery(workflowId: string, version: number, task: number, count: number | null) {
  return queryOptions({
    queryKey: runKeys.split(workflowId, version, task, count),
    queryFn: () => unwrap(client.GET(splitPath, {
      params: { path: { workflow: workflowId, version, task }, query: { count: count ?? undefined } },
    })).catch((error: unknown) => { throw withRefusalReason(error) }),
    // What the task holds moves with each split.
    staleTime: 0,
    gcTime: 0,
  })
}

/** Divides the parts off the task and answers the plan with them. */
export async function splitTask(workflowId: string, version: number, task: number, commandId: string, parts: SplitPart[]): Promise<Plan> {
  try {
    return await unwrap(client.POST(splitPath, {
      params: { path: { workflow: workflowId, version, task } }, body: { command_id: commandId, parts },
    }))
  } catch (error) { throw withRefusalReason(error) }
}

/** Puts a divided task back together. */
export async function unsplitTask(workflowId: string, version: number, task: number, commandId: string): Promise<Plan> {
  try {
    return await unwrap(client.POST(`${splitPath}/undo`, {
      params: { path: { workflow: workflowId, version, task } }, body: { command_id: commandId },
    }))
  } catch (error) { throw withRefusalReason(error) }
}

/** Runs the checks a divided task kept again. */
export async function closeSplit(workflowId: string, version: number, task: number): Promise<TaskRun> {
  try {
    return await unwrap(client.POST(`${splitPath}/close`, { params: { path: { workflow: workflowId, version, task } } }))
  } catch (error) { throw withRefusalReason(error) }
}
