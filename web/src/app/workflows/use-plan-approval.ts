// One job: approving the version of a plan that is on screen, and no other.

import { useMutation, useQueryClient } from '@tanstack/react-query'
import { type SyntheticEvent, useRef, useState } from 'react'
import { type Attempt, attemptFor } from '@/api/command-id'
import { ApiError } from '@/api/error'
import { approvePlan, type Plan, workflowsKey } from '@/api/workflows'

export function daemonCode(error: Error | null): string | null {
  return error instanceof ApiError && error.problem.kind === 'daemon' ? error.problem.code : null
}

/** For every place that offers the approval. The button takes `onButton`, which notes the revision the
 * person came to it with: one that arrived under the pointer or the keyboard is shown, not approved. */
export function usePlanApproval(plan: Plan) {
  const client = useQueryClient()
  const attempt = useRef<Attempt | null>(null)
  const cameWith = useRef<number | null>(null)
  // A second press can come before the page has drawn the first as pending.
  const locked = useRef(false)
  const [moved, setMoved] = useState(false)
  const refetch = () => client.invalidateQueries({ queryKey: workflowsKey })

  const approve = useMutation({
    mutationFn: ({ commandId, revision }: { commandId: string; revision: number }) =>
      approvePlan(plan.id, commandId, revision),
    // The answer is an `Approved`, not the plan: it is read again before the button can be pressed anew.
    onSuccess: () => {
      attempt.current = null
      return refetch()
    },
    // A plan that moved on (a new revision, or approved elsewhere) is read
    // again, so what is on screen is what the next press approves.
    onError: (error) => {
      const code = daemonCode(error)
      if (code !== 'REVISION_CONFLICT' && code !== 'WORKFLOW_FROZEN_IMMUTABLE') return
      // Told that it changed: the next press is for what is read now.
      cameWith.current = null
      void refetch()
    },
    onSettled: () => { locked.current = false },
  })

  const press = () => {
    if (locked.current) return
    const before = cameWith.current
    cameWith.current = plan.revision
    if (before !== null && before !== plan.revision) {
      approve.reset()
      setMoved(true)
      return
    }
    setMoved(false)
    locked.current = true
    // The same revision pressed again after a lost answer is a retry of the
    // same command; the plan at another revision is a new one.
    attempt.current = attemptFor(attempt.current, { workflow: plan.id, revision: plan.revision })
    approve.mutate({ commandId: attempt.current.commandId, revision: plan.revision })
  }
  const come = () => { cameWith.current ??= plan.revision }
  const leave = (event: SyntheticEvent<HTMLElement>) => {
    if (!event.currentTarget.matches(':hover, :focus')) cameWith.current = null
  }

  return {
    plan,
    /** What Core's delivery requirements still ask for; they block approval as surely as the plan's own blockers. */
    missing: plan.delivery?.approval_missing ?? [],
    pending: approve.isPending,
    /** It is no longer the plan the person pressed for: what is on screen is the newer one. */
    moved: moved || daemonCode(approve.error) === 'REVISION_CONFLICT',
    error: approve.error,
    press,
    onButton: { onPointerEnter: come, onFocus: come, onPointerLeave: leave, onBlur: leave },
  }
}

export type PlanApproval = ReturnType<typeof usePlanApproval>
