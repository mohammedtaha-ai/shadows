import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { CircleAlert, CircleCheck } from 'lucide-react'
import { Link } from '@tanstack/react-router'
import { useRef, useState } from 'react'
import { type Plan, approvePlan } from '@/api/workflows'
import { type Attempt, attemptFor } from '@/api/command-id'
import { ApiError } from '@/api/error'
import { workflowsKey } from '@/api/workflows'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { workflowsMessages } from './messages'
import { designKeys, editDesign, outcomesQuery } from '@/api/design'

/** Approve, with the validator's list above it. It stays enabled with
 * blockers: pressed anyway, the daemon's `422` lists what is missing. */
export function ApproveBar({ plan }: { plan: Plan }) {
  const t = useMessages(workflowsMessages)
  const queryClient = useQueryClient()
  const attempt = useRef<Attempt | null>(null)
  const refetch = () => void queryClient.invalidateQueries({ queryKey: workflowsKey })

  const approve = useMutation({
    mutationFn: ({ commandId, revision }: { commandId: string; revision: number }) =>
      approvePlan(plan.id, commandId, revision),
    // The answer is an `Approved`, not the plan: read the plan again.
    onSuccess: () => {
      attempt.current = null
      refetch()
    },
    // A plan that moved on (a new revision, or approved elsewhere) is read
    // again, so what is on screen is what the next press approves.
    onError: (error) => {
      const code = daemonCode(error)
      if (code === 'REVISION_CONFLICT' || code === 'WORKFLOW_FROZEN_IMMUTABLE') refetch()
    },
  })

  // Core's delivery requirements block approval as surely as the plan's own blockers.
  const missing = plan.delivery?.approval_missing ?? []

  const press = () => {
    if (approve.isPending) return
    // The same revision pressed again after a lost answer is a retry of the
    // same command; the plan at another revision is a new one.
    attempt.current = attemptFor(attempt.current, { workflow: plan.id, revision: plan.revision })
    approve.mutate({ commandId: attempt.current.commandId, revision: plan.revision })
  }

  return (
    <section
      aria-label={t('approvalLabel')}
      className="flex items-start justify-between gap-4 border-b border-border px-6 py-3"
    >
      <div className="min-w-0 space-y-2 text-xs">
        {plan.blockers.length === 0 && missing.length === 0 ? (
          <p className="flex items-center gap-1.5 text-muted-foreground">
            <CircleCheck className="size-3.5 text-success" aria-hidden />
            {t('nothingBlocks')}
          </p>
        ) : (
          <div>
            <p className="mb-1 flex items-center gap-1.5 text-muted-foreground">
              <CircleAlert className="size-3.5 text-destructive-foreground" aria-hidden />
              {t('beforeApproved')}
            </p>
            {plan.blockers.length > 0 && (
              <ul className="ms-5 list-disc space-y-0.5 text-foreground">
                {plan.blockers.map((b) => (
                  <li key={b.message} dir="auto">
                    {b.message}
                  </li>
                ))}
              </ul>
            )}
            <Requirements missing={missing} projectId={plan.project_id} planId={plan.plan_id} />
          </div>
        )}
        {approve.error !== null && <Refusal error={approve.error} />}
      </div>
      <Button onClick={press} disabled={approve.isPending} className="shrink-0">
        {approve.isPending ? t('approving') : t('approve')}
      </Button>
    </section>
  )
}

/** What Core says a draft still needs, each with the place that supplies it. */
function Requirements({ missing, projectId, planId }: { missing: readonly string[]; projectId: string; planId: string }) {
  const t = useMessages(workflowsMessages)
  if (missing.length === 0) return null
  return (
    <ul aria-label={t('requirementsLabel')} className="ms-5 list-disc space-y-0.5 text-foreground">
      {missing.includes('part') && (
        <li>
          <Link to="/projects/$projectId/workspace" params={{ projectId }}
            search={{ view: 'map' }} className="underline">{t('linkPart')}</Link>
        </li>
      )}
      {missing.includes('outcome') && (
        <li className="space-y-1">
          <Link to="/projects/$projectId/workspace" params={{ projectId }}
            search={{ view: 'roadmap' }} className="underline">{t('linkOutcome')}</Link>
          <OutcomePicker projectId={projectId} planId={planId} />
        </li>
      )}
    </ul>
  )
}

/** Ties the draft's plan to one of the project's top-level outcomes here, so a plan an external
 * agent wrote is ready for approval without a trip to the Roadmap. */
function OutcomePicker({ projectId, planId }: { projectId: string; planId: string }) {
  const t = useMessages(workflowsMessages)
  const client = useQueryClient()
  const outcomes = useQuery(outcomesQuery(projectId))
  const [chosen, setChosen] = useState('')
  const attempt = useRef<Attempt | null>(null)
  const link = useMutation({
    mutationFn: (body: Parameters<typeof editDesign>[1]) => editDesign(projectId, body),
    onSuccess: () => {
      attempt.current = null
      void client.invalidateQueries({ queryKey: designKeys.all(projectId) })
      void client.invalidateQueries({ queryKey: workflowsKey })
    },
  })
  const page = outcomes.data
  if (page === undefined || page.items.length === 0) return null
  const submit = () => {
    if (chosen === '' || link.isPending) return
    const request = {
      expected_revision: page.revision,
      ops: [{ kind: 'PlanLinkPut' as const, anchor: { kind: 'Outcome' as const, id: chosen }, plan: planId }],
    }
    attempt.current = attemptFor(attempt.current, request)
    link.mutate({ ...request, command_id: attempt.current.commandId })
  }
  return (
    <div className="flex items-center gap-2">
      <select aria-label={t('outcomeSelectLabel')} value={chosen} onChange={(e) => setChosen(e.target.value)}
        className="rounded-md border border-border bg-background px-2 py-1 text-xs">
        <option value="">{t('chooseOutcome')}</option>
        {page.items.map((o) => <option key={o.id} value={o.id}>{o.content.title}</option>)}
      </select>
      <Button size="sm" variant="outline" onClick={submit} disabled={chosen === '' || link.isPending}>{t('link')}</Button>
      {link.error !== null && <ErrorLine error={link.error} />}
    </div>
  )
}

function Refusal({ error }: { error: Error }) {
  const t = useMessages(workflowsMessages)
  const code = daemonCode(error)
  if (code === 'REVISION_CONFLICT') {
    return (
      <p role="alert" className="text-destructive-foreground">
        {t('changedWhileLooking')}
      </p>
    )
  }
  const problems =
    error instanceof ApiError && error.problem.kind === 'daemon' ? error.problem.problems : undefined
  if (code === 'WORKFLOW_VALIDATION_FAILED' && problems !== undefined) {
    return (
      <div role="alert" className="text-destructive-foreground">
        <p>{t('notApproved')}</p>
        <ul className="ms-5 list-disc space-y-0.5">
          {problems.map((p) => (
            <li key={p} dir="auto">
              {p}
            </li>
          ))}
        </ul>
      </div>
    )
  }
  return <ErrorLine error={error} />
}

function daemonCode(error: Error): string | null {
  return error instanceof ApiError && error.problem.kind === 'daemon' ? error.problem.code : null
}
