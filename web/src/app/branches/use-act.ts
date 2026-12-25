// One job: asking Core to act on a branch, the same key for a retry of the same request.
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useRef } from 'react'
import { actOnBranch, invalidateBranches, savePlanBranchAnswer, type BranchAct } from '@/api/branches'
import { attemptFor, type Attempt } from '@/api/command-id'

export function useAct(workflowId: string, task: number | null) {
  const cache = useQueryClient()
  const attempt = useRef<Attempt | null>(null)
  return useMutation({
    retry: false,
    mutationFn: (act: BranchAct) => {
      attempt.current = attemptFor(attempt.current, { workflowId, task, act })
      return actOnBranch(workflowId, attempt.current.commandId, act, task)
    },
    onSuccess: async saved => {
      attempt.current = null
      await savePlanBranchAnswer(cache, workflowId, saved)
      invalidateBranches(cache)
    },
    // A refusal means what was shown is old: read it again.
    onError: () => { attempt.current = null; invalidateBranches(cache) },
  })
}
