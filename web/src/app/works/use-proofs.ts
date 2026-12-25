// One job: everything the record holds for and against a work's result, read together.

import { useQuery, type UseQueryResult } from '@tanstack/react-query'
import { type Attempt, attemptChangesQuery, attemptChecksQuery, attemptsQuery, type TaskRun, taskRunQuery } from '@/api/runs'
import { placeOf } from '@/api/work-modes'
import { planQuery } from '@/api/workflows'
import { combinedChecksQuery, type Work, type WorkChanges } from '@/api/works'
import { combinedRows } from './combined-run'
import { type CheckRow, type Claim, claimsOf, sameCommit } from './evidence'
import type { Came, Proofs } from './verdict'

/** Which checks have run on the work's own result. */
export type Checked = 'all_passed' | 'not_all_passed' | 'none'

/** The facts a newer daemon adds to an attempt's row. */
type Reported = Attempt & {
  not_verified?: string[] | null
  range?: { changed_tests: { path: string }[] } | null
}

export interface WorkProofs {
  came: Came
  proofs: Proofs
  claims: readonly Claim[]
  /** Files outside what was agreed, from the project's folder. */
  outside: readonly string[]
  beyondUnread: boolean
  /** From the project's folder. */
  changedTests: readonly string[]
  /** From the top of the repository. */
  editedSince: readonly string[]
  /** Written by its agent after the result, and so not in it; from the top of the repository. */
  leftOut: readonly string[]
  /** Null: its report was never asked. Undefined: there is no report. */
  notVerified: readonly string[] | null | undefined
  attempt: Attempt | undefined
  run: TaskRun | undefined
  checked: Checked
  /** What was asked for all this, for the line that says how far each read got. */
  reads: readonly UseQueryResult<unknown, Error>[]
}

/** `changes` is the work's own list of files, which knows what was typed there and not saved yet. */
export function useProofs(work: Work, changes: WorkChanges | undefined): WorkProofs {
  const { owner } = work
  const task = owner.kind === 'task' ? owner : null
  const asked = task !== null
  const [workflow, version, number] = task === null ? ['', 0, 0] as const : [task.workflow_id, task.version, task.task] as const
  const plan = useQuery({ ...planQuery(workflow), enabled: asked })
  const attempts = useQuery({ ...attemptsQuery(workflow, version, number), enabled: asked })
  const run = useQuery({ ...taskRunQuery(workflow, version, number), enabled: asked })
  // A task can have been worked on in more than one place; only this one's attempts speak for it.
  const mine = attempts.data?.filter(attempt => {
    const { workspace_id } = placeOf(attempt)
    return workspace_id === undefined || workspace_id === work.id
  })
  const attempt = (mine?.find(entry => entry.state === 'committed') ?? mine?.[0]) as Reported | undefined
  const reported = attempt?.state === 'committed'
  const checks = useQuery({ ...attemptChecksQuery(attempt?.id ?? '', work.project_id), enabled: attempt !== undefined })
  const touched = useQuery({ ...attemptChangesQuery(attempt?.id ?? '', false), enabled: reported })

  const over = work.accepted_over != null
  const combined = useQuery({ ...combinedChecksQuery(work.id), enabled: asked && (over || work.reason?.kind === 'checks_not_passed') })
  const latest = combined.data
  // A run from before this attempt ended judged other files.
  const newest = latest != null && latest.finished_at !== null && Date.parse(latest.started_at) >= Date.parse(attempt?.ended_at ?? latest.started_at)
    ? combinedRows(latest, work.id) : []
  const alone = (checks.data?.checks ?? []) as readonly CheckRow[]
  const rows = [...newest, ...alone.filter(row => !newest.some(({ for_task, id }) => for_task === row.for_task && id === row.id))]
  const agreed = plan.data?.tasks.find(entry => entry.number === number)
  const editedSince = changes?.uncommitted ?? []
  const confirming = checks.data?.confirmation.state
  const claims = agreed === undefined || (attempt !== undefined && checks.data === undefined) ? [] : claimsOf({
    task: agreed, rows, running: confirming === 'running' || confirming === 'waiting',
    // What was let in over its checks never reads as proven. Without the run it was over, all there is ran on other files.
    over,
    changedSince: (over && newest.length === 0) || editedSince.length > 0
      || (work.result !== null && attempt?.commit != null && !sameCommit(work.result, attempt.commit)),
  })
  // Without a list of files in the agreement, no file can be outside it.
  const outside = touched.data !== undefined && touched.data.declared.length > 0
    ? touched.data.files.filter(file => !file.declared).map(file => file.path) : []
  const changedTests = attempt?.range?.changed_tests.map(test => test.path) ?? []
  const beyondUnread = reported && touched.data === undefined && touched.error !== null

  const own = attempt === undefined ? [plan, attempts] : reported ? [plan, attempts, checks, touched] : [plan, attempts, checks]
  const needed = combined.isEnabled ? [...own, combined] : own
  const lost = [plan, attempts, checks].some(read => read.data === undefined && read.error !== null)
  const waiting = needed.some(read => read.data === undefined && read.error === null)
  const passed = rows.length > 0 && rows.every(row => row.outcome === 'passed')
  const newestRun = run.data?.latest
  const came: Came = !asked ? 'going'
    : run.data === undefined ? run.error === null ? 'reading' : 'unread'
    : newestRun == null || newestRun.state === 'running' || newestRun.id !== mine?.[0]?.id ? 'going'
    : newestRun.state === 'committed' ? 'result' : 'stopped'
  return {
    came,
    proofs: !asked || (plan.data !== undefined && agreed === undefined) ? 'none' : lost ? 'unread' : waiting ? 'reading'
      : { claims, beyond: beyondUnread ? 'unread' : outside.length > 0 || changedTests.length > 0 },
    claims, outside, beyondUnread, changedTests, editedSince, leftOut: changes?.left_out ?? [],
    notVerified: reported ? attempt.not_verified ?? null : undefined,
    attempt, run: run.data,
    checked: rows.length === 0 ? 'none' : passed ? 'all_passed' : 'not_all_passed',
    reads: asked ? needed : [],
  }
}
