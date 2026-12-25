// One job: whose decision a task's finished result waits for, and the work it is taken on.

import { useQuery } from '@tanstack/react-query'
import { awaitingJudgment, type TaskRun } from '@/api/runs'
import { standingQuery } from '@/api/standing'

export interface Decision {
  /** Null where nobody is named: nothing waits, its checks still run, or who hears of it is not known. */
  whose: 'person' | 'planner' | null
  /** The work with a folder of its own whose page takes the decision; null where this page does. */
  workId: string | null
}

export function useDecision({ workflowId, version, task, run, planner }: {
  workflowId: string; version: number; task: number; run: TaskRun
  /** A Planner of ours wrote the plan. */
  planner: boolean
}): Decision {
  // Core's own list of what waits for the person, which Today shows: the two pages say the same.
  const row = useQuery({ ...standingQuery, select: standing => standing.projects.flatMap(project => project.waiting).find(({ kind, at }) =>
    kind === 'result' && at.workflow_id === workflowId && at.version === version && at.task === task) ?? null }).data ?? null
  const committed = !run.done && run.latest?.state === 'committed' ? run.latest.workspace_id : null
  const workId = row?.at.work_id ?? committed
  const checks = run.confirmation?.state
  const checking = row === null ? checks === 'waiting' || checks === 'running' : row.held?.kind === 'checking'
  if (checking) return { whose: null, workId }
  return { whose: row !== null ? 'person' : planner && awaitingJudgment(run) ? 'planner' : null, workId }
}
