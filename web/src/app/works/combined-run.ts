// One job: what the checks came to that ran on a work's files together with the person's.

import { taskLabel } from '@/api/task-label'
import type { CombinedChecks } from '@/api/works'
import type { CheckRow } from './evidence'

/** The checks that did not pass; the last two lists are among `checks`. */
export interface NotPassed { checks: string[]; not_run?: string[]; proved_nothing?: string[] }

const passed = (check: CombinedChecks['checks'][number]) => check.outcome === 'passed' && !check.proved_nothing

/** Null for a run that still goes on, was cut short, or passed: there is nothing to overrule. */
export function notPassed(run: CombinedChecks | null | undefined): NotPassed | null {
  if (run == null || run.finished_at === null || run.checks.every(passed)) return null
  const several = new Set(run.checks.map(check => `${check.workflow_id} ${check.task}`)).size > 1
  const names = (which: (check: CombinedChecks['checks'][number]) => boolean) =>
    run.checks.filter(which).map(check => several ? `${taskLabel(check.task)} ${check.id}` : check.id)
  return {
    checks: names(check => !passed(check)), not_run: names(check => check.outcome === 'not_run'),
    proved_nothing: names(check => check.outcome !== 'not_run' && check.proved_nothing),
  }
}

/** The run's own answer for each check of one work, newer than what the check said of the work alone. */
export function combinedRows(run: CombinedChecks, workId: string): CheckRow[] {
  return run.checks.filter(check => check.work === workId).map(check => ({
    for_task: check.task, id: check.id, by_shadows: check.run.length === 0, run: check.run, outcome: check.outcome,
    proved_nothing: check.proved_nothing, exit_code: check.exit_code, output: check.output, truncated: check.truncated, basis: check.basis,
    head_before: run.commit, head_after: run.commit, checked_commit: 'same', started_at: run.started_at, finished_at: run.finished_at,
    folder: null, matches: null, reported: null, reported_note: null, together: true,
  } as CheckRow))
}
