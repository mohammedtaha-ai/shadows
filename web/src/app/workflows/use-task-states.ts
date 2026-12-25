// One job: where each task of an approved version stands, from Core's progress of the plan.

import { useQuery } from '@tanstack/react-query'
import { useMemo } from 'react'
import { type Plan, planProgressQuery } from '@/api/workflows'
import { progressState } from '../task-state'
import type { TaskStates } from './phase-layout'

/** A draft has none: its tasks cannot begin, so saying Not started on each would tell nothing. */
export function useTaskStates(plan: Plan | undefined): TaskStates | undefined {
  const approved = plan?.state === 'Frozen'
  const { data, error } = useQuery({ ...planProgressQuery(plan?.id ?? '', plan?.version ?? 0), enabled: approved })
  const tasks = plan?.tasks
  return useMemo(() => approved && tasks !== undefined
    ? new Map(tasks.map((task) => [task.number, progressState({ data, error }, task.number)]))
    : undefined, [approved, tasks, data, error])
}
