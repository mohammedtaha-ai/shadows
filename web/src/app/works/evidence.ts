// One job: how far each line agreed for a task is proven by the checks that ran on its result.
//
// Core's rows say what each check did; which agreed lines a check proves is in the task's own
// contract. A line counts as proven only when nothing at all speaks against it.

import type { CheckResult } from '@/api/runs'
import type { PlanTask } from '@/api/workflows'

/** From the worst to the best: a line stands no better than the worst of its checks. */
const ORDER = ['failed', 'proved_nothing', 'not_run', 'no_check', 'running', 'older_files', 'beside', 'proven'] as const
export type Proof = (typeof ORDER)[number]

export type CheckRow = CheckResult & {
  /** It ran on the work's files together with the person's. */
  together?: boolean
}

export interface Claim {
  key: string
  /** The agreed line; null for a check that stands for none of them. */
  text: string | null
  proof: Proof
  /** The checks the answer comes from, the ones that did not run yet left out. */
  rows: CheckRow[]
  /** The names of its checks that left no row at all. */
  missing: string[]
}

export interface Evidence {
  task: Pick<PlanTask, 'number' | 'acceptance' | 'contract'>
  rows: readonly CheckRow[]
  /** Some check is still to run, or runs now. */
  running: boolean
  /** The files are not the ones the checks saw: they were changed since. */
  changedSince: boolean
  /** The person let the files in although others of these checks did not pass, so nothing here proves them. */
  over?: boolean
}

function proofOf(row: CheckRow | undefined, { running, changedSince, over = false }: Evidence): Proof {
  if (row === undefined || row.outcome == null) return running ? 'running' : 'not_run'
  if (row.proved_nothing === true) return 'proved_nothing'
  if (row.outcome === 'not_run') return 'not_run'
  if (row.outcome !== 'passed') return 'failed'
  // Null: recorded before Shadows looked whether the command tested anything.
  if (row.proved_nothing !== false) return 'proved_nothing'
  return changedSince || row.checked_commit === 'another' ? 'older_files' : over ? 'beside' : 'proven'
}

const worst = (proofs: readonly Proof[]): Proof => ORDER.find(proof => proofs.includes(proof)) ?? 'no_check'

/** Every agreed line in the plan's order, then the checks that stand for no line. */
export function claimsOf(evidence: Evidence): Claim[] {
  const { task, rows } = evidence
  const own = (id: string) => rows.find(row => row.for_task === task.number && row.id === id && !row.by_shadows)
  const checks = task.contract?.checks ?? []
  const agreed = task.acceptance.map((line): Claim => {
    const named = checks.filter(check => check.proves?.includes(line.number))
    return {
      key: `line-${line.number}`, text: line.text,
      proof: worst(named.map(check => proofOf(own(check.id), evidence))),
      rows: named.flatMap(check => own(check.id) ?? []),
      missing: named.filter(check => own(check.id) === undefined).map(check => check.id),
    }
  })
  const used = new Set(agreed.flatMap(claim => claim.rows))
  return [...agreed, ...rows.filter(row => !used.has(row)).map((row): Claim => ({
    key: `check-${row.for_task}-${row.id}`, text: null, proof: proofOf(row, evidence), rows: [row], missing: [],
  }))]
}

/** Whether one of their checks ended well and showed nothing of the work, which nobody may take for a pass unsaid. */
export const passedForNothing = (claims: readonly Claim[]): boolean =>
  claims.some(claim => claim.rows.some(row => row.outcome === 'passed' && row.proved_nothing === true))

/** Whether two commit ids name one commit, when either may be shortened. */
export function sameCommit(a: string, b: string): boolean {
  return a !== '' && b !== '' && (a.startsWith(b) || b.startsWith(a))
}
