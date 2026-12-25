// One task's run state and mutations, with replay keys for commands that carry them.

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef } from 'react'
import { type Attempt, type ExecutorInput, type TaskRun, attemptsQuery, invalidateExecutorChoices,
  invalidateRuns, markTaskDone, saveTaskRunAnswer, setAsideOf, setTaskExecutor, startAttempt, stopAttempt, taskRunQuery, workCareQuery } from '@/api/runs'
import { chooseTaskTier, saveTaskTier, type TaskTier } from '@/api/workflows'
import { ApiError } from '@/api/error'
import { attemptFor, type Attempt as Command } from '@/api/command-id'

const CLASH_REREAD_MS = 3_000

/** A failed call that got an answer ends the command; only a lost one keeps its key for the retry. */
function answered(error: unknown): boolean {
  return !(error instanceof ApiError) || error.problem.kind !== 'unreachable'
}

export function useTaskRun(workflowId: string, version: number, task: number) {
  const queryClient = useQueryClient()
  const startCommand = useRef<Command | null>(null)
  const doneCommand = useRef<Command | null>(null)
  const executorCommand = useRef<Command | null>(null)
  const tierCommand = useRef<Command | null>(null)

  const refresh = () => { invalidateRuns(queryClient) }

  const start = useMutation({
    mutationFn: (withoutSaved: boolean) => {
      startCommand.current = attemptFor(startCommand.current, { withoutSaved })
      return startAttempt(workflowId, version, task, startCommand.current.commandId, withoutSaved)
    },
    onSuccess: () => { startCommand.current = null },
    onError: (error) => { if (answered(error)) startCommand.current = null },
    // Whether it started or was refused, the state moved: read it again.
    onSettled: refresh,
  })
  const executor = useMutation({
    mutationFn: (input: ExecutorInput) => {
      executorCommand.current = attemptFor(executorCommand.current, input)
      return setTaskExecutor(workflowId, version, task, executorCommand.current.commandId, input)
    },
    onSuccess: () => { executorCommand.current = null },
    onError: (error) => { if (answered(error)) executorCommand.current = null },
    onSettled: () => invalidateExecutorChoices(queryClient),
  })

  // Core records the attempt as running before Start answers; TaskProgressChanged on the project stream
  // refreshes the task, so the running attempt shows without waiting for the answer.
  const run = useQuery({
    ...taskRunQuery(workflowId, version, task),
    // The person clears a clash in the project folder, and no event reports that: read again only while it stands.
    refetchInterval: ({ state: { data } }) => data !== undefined
      && (data.start.code === 'saved_clash' || (setAsideOf(data)?.clash.length ?? 0) > 0) ? CLASH_REREAD_MS : false,
  })
  const attempts = useQuery(attemptsQuery(workflowId, version, task))

  // The Planner can start a new attempt without the page asking: when the latest one changes, read the list again.
  const latestKey = run.data?.latest ? `${run.data.latest.id}:${run.data.latest.state}` : null
  const seenKey = useRef(latestKey)
  useEffect(() => {
    if (seenKey.current === latestKey) return
    seenKey.current = latestKey
    void queryClient.invalidateQueries({ queryKey: attemptsQuery(workflowId, version, task).queryKey })
  }, [latestKey, queryClient, workflowId, version, task])

  const stop = useMutation<Attempt, Error, string>({
    mutationFn: stopAttempt,
    onSettled: refresh,
  })

  const done = useMutation<TaskRun, Error, { done: boolean; reason?: string }>({
    mutationFn: (value) => {
      doneCommand.current = attemptFor(doneCommand.current, value)
      return markTaskDone(workflowId, version, task, doneCommand.current.commandId, value.done, value.reason)
    },
    onSuccess: async (answer) => {
      doneCommand.current = null
      await saveTaskRunAnswer(queryClient, workflowId, version, task, answer)
    },
    onError: (error) => { if (answered(error)) doneCommand.current = null },
  })

  const tier = useMutation({
    mutationFn: (chosen: TaskTier['chosen']) => {
      tierCommand.current = attemptFor(tierCommand.current, { chosen })
      return chooseTaskTier(workflowId, task, tierCommand.current.commandId, chosen)
    },
    onSuccess: async (answer) => {
      tierCommand.current = null
      await saveTaskTier(queryClient, workflowId, answer)
      void queryClient.invalidateQueries({ queryKey: workCareQuery(workflowId, version, task).queryKey })
    },
    onError: (error) => { if (answered(error)) tierCommand.current = null },
  })

  return { run, attempts, start, stop, done, executor, tier }
}
