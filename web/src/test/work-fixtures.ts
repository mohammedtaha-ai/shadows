// One job: a finished work of task T1 with its checks, as Core answers it, for the pages that read one. Test-only.

import type { AttemptChecks, CheckResult, Confirmation } from '@/api/runs'
import type { CombinedChecks, Prepared, Work, WorkChanges } from '@/api/works'
import { attemptChecksFixture, planFixture, planTask } from './contract-fixtures'
import { answers } from './fake-daemon'
import type { Answer } from './test-app'

export const workFixture = (over: Partial<Work> = {}): Work => ({
  id: 'k1', project_id: 'p1', number: 1, owner: { kind: 'task', workflow_id: 'w1', version: 1, task: 1 },
  folder: 'C:/copies/k1/shop', prefix: 'shop/', branch: 'shadows/work-1', base: 'aaaaaaaaaaaa', result: 'bbbbbbbbbbbb',
  result_tree: 'tree-1', stands_on: [], state: 'ready', reason: null, applied_commit: null, accepted_over: null, deleted: null,
  created_at: '2026-12-24T10:00:00Z', updated_at: '2026-12-24T11:00:00Z', ...over,
})

export const workChangesFixture = (over: Partial<WorkChanges> = {}): WorkChanges => ({
  files: [
    { path: 'shop/orders.ts', change: 'modified', added: 12, removed: 3, writers: [{ kind: 'agent', name: 'Codex' }] },
    { path: 'shop/notes.md', change: 'added', added: 4, removed: 0, writers: [{ kind: 'agent', name: 'Codex' }, { kind: 'person' }] },
  ],
  commits: [], left_out: [], uncommitted: [], not_kept: [], ...over,
})

export const preparedFixture = (over: Partial<Prepared> = {}): Prepared => ({
  id: 'r1', project_id: 'p1', branch: 'refs/heads/main', head: 'aaaaaaaaaaaa', commit: 'cccccccccccc', tree: 'tree-1', takes: ['k1'],
  files: workChangesFixture().files, ...over,
})

/** The facts a newer daemon adds to a check, before the generated types name them. */
type Newer = { proved_nothing?: boolean | null; checked_commit?: 'same' | 'another' | null }

export const checkFixture = (id: string, over: Partial<CheckResult> & Newer = {}): CheckResult => ({
  for_task: 1, id, by_shadows: false, run: ['npm', 'test', id], folder: null, reported: null, reported_note: null,
  outcome: 'passed', matches: null, exit_code: 0, proved_nothing: false, checked_commit: 'same',
  head_before: 'bbbbbbbbbbbb', head_after: 'bbbbbbbbbbbb', output: null, truncated: false,
  started_at: '2026-12-24T11:00:00Z', finished_at: '2026-12-24T11:01:00Z', ...over,
} as CheckResult)

export const checksOfWork = (state: Confirmation['state'] | 'partly_proved' | 'proved_nothing', ...checks: CheckResult[]): AttemptChecks =>
  attemptChecksFixture(state as Confirmation['state'], checks)

export const passedChecks = (): AttemptChecks => checksOfWork('passed', checkFixture('c1'), checkFixture('c2'))

/** Its checks on its files together with the person's: `c2` did not pass there. */
export const combinedFixture = (over: Partial<CombinedChecks> = {}): CombinedChecks => ({
  id: 'run1', prepared: 'r0', commit: 'dddddddddddd', tree: 'tree-1', started_at: '2026-12-24T12:00:00Z', finished_at: '2026-12-24T12:01:00Z',
  checks: [
    { work: 'k1', workflow_id: 'w1', task: 1, id: 'c1', run: ['npm', 'test', 'c1'], outcome: 'passed', proved_nothing: false, exit_code: 0, output: '', truncated: false },
    { work: 'k1', workflow_id: 'w1', task: 1, id: 'c2', run: ['npm', 'test', 'c2'], outcome: 'failed', proved_nothing: false, exit_code: 1, output: 'expected 5, got 0', truncated: false },
  ], ...over,
})

/** What the task's one attempt reported. */
export const attemptOfWork = (over: Record<string, unknown> = {}) => ({
  id: 'a1', project_id: 'p1', workflow_id: 'w1', version: 1, task: 1, number: 1, thread_id: 't2', harness: 'codex', model: 'fake-large',
  state: 'committed', commit: 'bbbbbbbbbbbb', mode: 'isolated', mode_from: 'default', workspace_id: 'k1', not_verified: [],
  range: { start: 'a'.repeat(40), whole: true, commits: [], more_commits: 0, changed_tests: [] }, ...over,
})

interface Given { work?: Work; checks?: AttemptChecks; changes?: WorkChanges; attempt?: Record<string, unknown> }

/** A daemon whose project holds `work`, a result every agreed line of which is proven unless told otherwise. */
export function workAnswers({ work = workFixture(), checks = passedChecks(), changes = workChangesFixture(), attempt }: Given = {}): Record<string, Answer> {
  const task = { ...planTask(1, 'Save the order', { acceptance: [
    { number: 1, text: 'The order is saved' }, { number: 2, text: 'A wrong price is refused' },
  ] }), contract: { checks: [{ id: 'c1', run: ['npm', 'test', 'c1'], proves: [1] }, { id: 'c2', run: ['npm', 'test', 'c2'], proves: [2] }] } }
  return {
    ...answers({ plan: planFixture({ state: 'Frozen', tasks: [task] as never }), attempts: [attemptOfWork(attempt)] }),
    'GET /api/attempts/a1/checks': checks,
    'GET /api/attempts/a1/changes': { declared: [], files: [], writes: 0, source: 'commit', more: 0 },
    'GET /api/projects/p1/works': [work],
    [`GET /api/works/${work.id}`]: work,
    [`GET /api/works/${work.id}/changes`]: changes,
    [`GET /api/works/${work.id}/combined-checks`]: null,
    'POST /api/projects/p1/works/prepare': { kind: 'ready', prepared: preparedFixture() },
    'DELETE /api/works/prepared/r1': () => new Response(null, { status: 204 }),
  }
}

/** The task's run, whose one attempt is the work's. */
export const runOfWork = (over: Record<string, unknown> = {}, attempt: Record<string, unknown> = {}) => ({
  task: 1, done: false, done_at: null, done_by: null, done_reason: null, stands_over: null, no_longer_holds: false, needs: [], executor: null,
  latest: attemptOfWork(attempt), confirmation: null, author_waiting: false, closing: null, start: { code: 'attempted', reason: null, tasks: [], agents: [] }, ...over,
})

/** A committed attempt nobody has judged: Core holds its work `open` until the task is marked done, then answers it `ready`. */
export function unjudgedAnswers(given: Omit<Given, 'work'> & { work?: Partial<Work> } = {}): Record<string, Answer> {
  let done = false
  const work = () => workFixture(done ? { state: 'ready' } : { state: 'open', result: null, result_tree: null, ...given.work })
  const run = () => runOfWork(done ? { done, done_by: 'person', done_at: '2026-12-24T12:00:00Z', stands_over: 'passed' } : {}, given.attempt)
  return {
    ...workAnswers({ ...given, work: work() }),
    'GET /api/projects/p1/works': () => Response.json([work()]),
    'GET /api/works/k1': () => Response.json(work()),
    'GET /api/workflows/w1/versions/1/tasks/1': () => Response.json(run()),
    'PUT /api/workflows/w1/versions/1/tasks/1/done': () => { done = true; return Response.json(run()) },
  }
}

export const refused = (code: string, over: { works?: string[]; files?: string[] } = {}) =>
  () => Response.json({ code, reason: `core said ${code}`, works: [], files: [], ...over }, { status: 409 })
