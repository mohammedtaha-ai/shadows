// One job: a work: the files an agent made apart from the person's, and the way they come in or go.
import { queryOptions, type QueryClient } from '@tanstack/react-query'
import type { FileDifference } from './code'
import { ApiError, retryLost } from './error'
import type { CheckResult } from './runs'
import { writeSaved } from './saved-answer'
import { client, unwrap, unwrapEmpty } from './transport'

/** What a work is made for. */
export type WorkOwner =
  | { kind: 'task'; workflow_id: string; version: number; task: number }
  | { kind: 'thread'; thread_id: string }

export type WorkState = 'opening' | 'open' | 'ready' | 'applying' | 'applied' | 'undone' | 'rejected' | 'deleted'

/** Core's `Workspace`. */
export interface Work {
  id: string
  project_id: string
  /** Counts the project's works. */
  number: number
  owner: WorkOwner
  /** The project's folder as this work has it. */
  folder: string
  /** Where the project's folder lies in its repository; empty at the top. */
  prefix: string
  branch: string
  base: string
  result: string | null
  result_tree: string | null
  stands_on: string[]
  state: WorkState
  /** Why a ready result waits, or why a step could not be settled. */
  reason: Held | null
  applied_commit: string | null
  /** The person let it in over checks that did not pass. It stays when the work is taken back out or deleted. */
  accepted_over: AcceptedOver | null
  deleted: Deleted | null
  created_at: string
  updated_at: string
}

export interface AcceptedOver { checks: string[]; reason: string; at: string }

/** A rule of the person's policy that a result does not meet. */
export type PolicyRule =
  | { rule: 'no_policy' | 'unreadable' | 'not_known' | 'changed_after_report' | 'done_over_failure' }
  | { rule: 'incomplete'; missing: string }
  | { rule: 'sensitive'; path: string; pattern: string }
  | { rule: 'outside_project' | 'binary' | 'dependencies'; path: string }
  | { rule: 'too_many_files'; files: number; limit: number }
  | { rule: 'too_many_lines'; lines: number; limit: number }
  | { rule: 'takes_others'; works: string[] }
  | { rule: 'unproven'; items: string[] }
  | { rule: 'tests_changed'; paths: string[] }

export type Held =
  | { kind: 'conflict' | 'your_edits' | 'files_in_use'; files: string[] }
  /** `not_run` and `proved_nothing` are among `checks`. */
  | { kind: 'checks_not_passed'; checks: string[]; not_run: string[]; proved_nothing: string[] }
  /** `checking` waits for its checks, not for the person. */
  | { kind: 'no_checks' | 'checking' }
  | { kind: 'policy'; rule: PolicyRule }
  | { kind: 'failed'; message: string }

/** What was nowhere else, and where it is kept. */
export interface Deleted { files: number; commits: number; kept_ref: string | null }

export type Writer = { kind: 'agent'; name: string } | { kind: 'person' } | { kind: 'unknown' }

export interface WorkFile {
  /** From the top of the repository, the work's `prefix` first. */
  path: string
  change: 'added' | 'modified' | 'deleted'
  /** Null for a file that is not text. */
  added: number | null
  removed: number | null
  writers: Writer[]
}

export interface WorkChanges {
  files: WorkFile[]
  /** The oldest first. */
  commits: { commit: string; subject: string; at: string; writer: Writer }[]
  /** What its agent alone wrote after the result: not in it, and accepting does not bring it in. */
  left_out: string[]
  /** What the person typed there and has not saved to git: accepting takes it in as theirs. */
  uncommitted: string[]
  /** What deleting the work would lose. */
  not_kept: string[]
}

/** A result combined with the person's branch, aside: nothing of theirs has moved. */
export interface Prepared {
  id: string
  project_id: string
  branch: string
  head: string
  commit: string
  tree: string
  /** Every work that comes in with it. */
  takes: string[]
  files: WorkFile[]
}

/** The checks of a prepared result's works, run on their files together with the person's. */
export interface CombinedChecks {
  id: string
  /** The prepared result they ran on, and its commit and files as one id. */
  prepared: string
  commit: string
  tree: string
  started_at: string
  /** Null while they run, and for good when Shadows stopped before they ended. */
  finished_at: string | null
  checks: {
    work: string
    workflow_id: string
    task: number
    id: string
    run: string[]
    outcome: NonNullable<CheckResult['outcome']>
    proved_nothing: boolean
    exit_code: number | null
    output: string
    truncated: boolean
  }[]
}

/** The person's word over one run that did not pass. */
export interface Despite { run: string; commit: string; reason: string }

export type Preparing = { kind: 'ready'; prepared: Prepared } | { kind: 'conflict'; work: string; files: string[] }
export type Accepting = { kind: 'applied'; commit: string; works: string[] } | { kind: 'held'; reason: Held } | { kind: 'checking' }
export type Undoing = { kind: 'undone'; commit: string | null } | { kind: 'held'; reason: Held }

/** Core's no to a work's command: `code` is matched on, `reason` is Core's own text. */
export interface WorkRefusal { code: string; reason: string; works: string[]; files: string[] }

// Until the document names the routes, their answers are typed here.
type Ids = Record<string, string>
interface Init { params: { path?: Ids; query?: Record<string, string | boolean> }; body?: unknown }
type Answer<T> = Promise<{ data?: T; error?: unknown; response: Response }>
type Call = <T>(path: string, init: Init) => Answer<T>
const get = client.GET as unknown as Call
const post = client.POST as unknown as Call
const remove = client.DELETE as unknown as Call

const workKeys = {
  all: ['works'] as const,
  list: (projectId: string) => ['works', 'list', projectId] as const,
  one: (id: string) => ['works', 'one', id] as const,
  changes: (id: string) => ['works', 'one', id, 'changes'] as const,
  combined: (id: string) => ['works', 'one', id, 'combined-checks'] as const,
  difference: (id: string, path: string) => ['works', 'one', id, 'difference', path] as const,
}

/** Every work of a project in the order they were made, deleted ones too. */
export function worksQuery(projectId: string) {
  return queryOptions({
    queryKey: workKeys.list(projectId), retry: retryLost,
    queryFn: () => unwrap(get<Work[]>('/api/projects/{id}/works', { params: { path: { id: projectId } } })),
  })
}

export function workQuery(id: string) {
  return queryOptions({
    queryKey: workKeys.one(id), retry: retryLost,
    queryFn: () => unwrap(get<Work>('/api/works/{work}', { params: { path: { work: id } } })),
  })
}

/** Typing into a work's files sends no event, so an open one is read again while the page is visible. */
export function workChangesQuery(id: string, open: boolean) {
  return queryOptions({
    queryKey: workKeys.changes(id), retry: retryLost,
    queryFn: () => unwrap(get<WorkChanges>('/api/works/{work}/changes', { params: { path: { work: id } } })),
    refetchInterval: open ? 10_000 : false,
    refetchIntervalInBackground: false,
  })
}

export function workDifferenceQuery(id: string, path: string) {
  return queryOptions({
    queryKey: workKeys.difference(id, path), retry: retryLost,
    queryFn: () => unwrap(get<FileDifference>('/api/works/{work}/difference', { params: { path: { work: id }, query: { path } } })),
  })
}

/** The newest run on the combined files; null when there was none. */
export function combinedChecksQuery(id: string) {
  return queryOptions({
    queryKey: workKeys.combined(id), retry: retryLost,
    queryFn: () => unwrap(get<CombinedChecks | null>('/api/works/{work}/combined-checks', { params: { path: { work: id } } })),
  })
}

/** Combines works with the person's branch, aside. It moves nothing of theirs, so it needs no command. */
export function prepareWorks(projectId: string, works: string[]): Promise<Preparing> {
  return unwrap(post<Preparing>('/api/projects/{id}/works/prepare', { params: { path: { id: projectId } }, body: { works } }))
}

/** The person closed the dialog: what was combined for it goes. */
export function discardPrepared(prepared: string): Promise<void> {
  return unwrapEmpty(remove('/api/works/prepared/{prepared}', { params: { path: { prepared } } }))
}

/** `despite` names the run that did not pass and the prepared result it ran on; null leaves it to the checks. */
export function acceptPrepared(commandId: string, prepared: string, despite: Despite | null): Promise<Accepting> {
  return unwrap(post<Accepting>('/api/works/accept', { params: {}, body: { command_id: commandId, prepared, despite } }))
}

export function undoWork(id: string, commandId: string): Promise<Undoing> {
  return unwrap(post<Undoing>('/api/works/{work}/undo', { params: { path: { work: id } }, body: { command_id: commandId } }))
}

/** Answers every work that is rejected now by this. */
export function rejectWork(id: string, commandId: string, includeDependents: boolean): Promise<{ works: string[] }> {
  return unwrap(post<{ works: string[] }>('/api/works/{work}/reject', {
    params: { path: { work: id } }, body: { command_id: commandId, include_dependents: includeDependents },
  }))
}

export function deleteWork(id: string, commandId: string, acceptNotKept: boolean): Promise<Deleted> {
  return unwrap(remove<Deleted>('/api/works/{work}', {
    params: { path: { work: id }, query: { command_id: commandId, accept_not_kept: acceptNotKept } },
  }))
}

/** The work is open again, and `words` are the next message its agent gets. */
export function sendBackWork(id: string, commandId: string, words: string): Promise<Work> {
  return unwrap(post<Work>('/api/works/{work}/send-back', { params: { path: { work: id } }, body: { command_id: commandId, words } }))
}

/** Its agent is stopped and told; the answer's `folder` is where the person works. */
export function takeOverWork(id: string, commandId: string): Promise<Work> {
  return unwrap(post<Work>('/api/works/{work}/take-over', { params: { path: { work: id } }, body: { command_id: commandId } }))
}

export async function saveWorkAnswer(client: QueryClient, work: Work): Promise<void> {
  await writeSaved<Work>(client, workKeys.one(work.id), work)
  void client.invalidateQueries({ queryKey: workKeys.list(work.project_id) })
}

/** One work moved on: its own reads, and the list it stands in. */
export function invalidateWork(client: QueryClient, projectId: string, id: string): void {
  void client.invalidateQueries({ queryKey: workKeys.list(projectId) })
  void client.invalidateQueries({ queryKey: workKeys.one(id) })
}

/** An answer that can have moved several works, or a stream that was away. */
export function invalidateWorks(client: QueryClient): Promise<void> {
  return client.invalidateQueries({ queryKey: workKeys.all })
}

/** The refusal inside a failed call, or null for any other failure. */
export function workRefusal(error: unknown): WorkRefusal | null {
  if (!(error instanceof ApiError) || error.problem.kind !== 'http' || error.problem.status !== 409) return null
  try {
    const { code, reason, works, files } = JSON.parse(error.problem.body) as Record<string, unknown>
    if (typeof code !== 'string' || typeof reason !== 'string') return null
    const texts = (value: unknown) => Array.isArray(value) ? value.filter(item => typeof item === 'string') : []
    return { code, reason, works: texts(works), files: texts(files) }
  } catch { return null }
}
