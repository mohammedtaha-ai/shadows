// One job: the approval of a plan as a person meets it: what must be settled first, the button, a refusal.

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { CircleAlert, CircleCheck } from 'lucide-react'
import { type ComponentProps, useRef, useState } from 'react'
import { type Attempt, attemptFor } from '@/api/command-id'
import { designKeys, editDesign, outcomesQuery, partsQuery } from '@/api/design'
import { ApiError } from '@/api/error'
import { workflowsKey } from '@/api/workflows'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { useFocusReturn } from '../focus-return'
import { workflowsMessages } from './messages'
import { daemonCode, type PlanApproval } from './use-plan-approval'

/** Enabled with blockers too: pressed anyway, Core's refusal lists what is missing. */
export function ApproveButton({ approval, size, className }: { approval: PlanApproval } & Pick<ComponentProps<typeof Button>, 'size' | 'className'>) {
  const t = useMessages(workflowsMessages)
  const pressed = useFocusReturn(approval.pending)
  return (
    <Button type="button" size={size} className={className} disabled={approval.pending} {...approval.onButton}
      onClick={(e) => {
        pressed(e.currentTarget)
        approval.press()
      }}>
      {approval.pending ? t('approving') : t('approve')}
    </Button>
  )
}

/** What stands before the approval, each with what settles it, and why the last press was refused. */
export function ApprovalNeeds({ approval }: { approval: PlanApproval }) {
  const t = useMessages(workflowsMessages)
  const { plan, missing } = approval
  return (
    <div className="min-w-0 space-y-2 text-xs">
      {plan.blockers.length === 0 && missing.length === 0 ? (
        <p className="flex items-center gap-1.5 text-muted-foreground">
          <CircleCheck className="size-3.5 shrink-0 text-success" aria-hidden />
          {t('nothingBlocks')}
        </p>
      ) : (
        <div>
          <p className="mb-1 flex items-center gap-1.5 text-muted-foreground">
            <CircleAlert className="size-3.5 shrink-0 text-destructive-foreground" aria-hidden />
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
      <Refusal approval={approval} />
    </div>
  )
}

/** What Core says a draft still needs, each with the place that supplies it. */
function Requirements({ missing, projectId, planId }: { missing: readonly string[]; projectId: string; planId: string }) {
  const t = useMessages(workflowsMessages)
  const parts = useQuery({ ...partsQuery(projectId), enabled: missing.includes('part') })
  const outcomes = useQuery({ ...outcomesQuery(projectId), enabled: missing.includes('outcome') })
  if (missing.length === 0) return null
  return (
    <ul aria-label={t('requirementsLabel')} className="ms-5 list-disc space-y-1 text-foreground">
      {missing.includes('part') && (
        <li className="space-y-1">
          <Link to="/projects/$projectId/workspace" params={{ projectId }}
            search={{ view: 'map' }} className="underline">{t('linkPart')}</Link>
          <LinkPicker kind="Part" label={t('partSelectLabel')} choose={t('choosePart')} page={parts.data} error={parts.error}
            projectId={projectId} planId={planId} />
        </li>
      )}
      {missing.includes('outcome') && (
        <li className="space-y-1">
          <Link to="/projects/$projectId/workspace" params={{ projectId }}
            search={{ view: 'roadmap' }} className="underline">{t('linkOutcome')}</Link>
          <LinkPicker kind="Outcome" label={t('outcomeSelectLabel')} choose={t('chooseOutcome')} page={outcomes.data} error={outcomes.error}
            projectId={projectId} planId={planId} />
        </li>
      )}
    </ul>
  )
}

/** Ties the draft's plan to one of the project's top-level parts or outcomes here, so it is ready
 * for approval without a trip to the map or the roadmap. */
function LinkPicker({ kind, label, choose, page, error, projectId, planId }: {
  kind: 'Part' | 'Outcome'
  label: string
  choose: string
  page: { revision: number; items: readonly { id: string; content: { title: string } }[] } | undefined
  error: Error | null
  projectId: string
  planId: string
}) {
  const t = useMessages(workflowsMessages)
  const client = useQueryClient()
  const [chosen, setChosen] = useState('')
  const attempt = useRef<Attempt | null>(null)
  const link = useMutation({
    mutationFn: (body: Parameters<typeof editDesign>[1]) => editDesign(projectId, body),
    onSuccess: () => {
      attempt.current = null
      return Promise.all([
        client.invalidateQueries({ queryKey: designKeys.all(projectId) }),
        client.invalidateQueries({ queryKey: workflowsKey }),
      ])
    },
    // The map or the roadmap may have moved on: the next press names what is there now.
    onError: () => void client.invalidateQueries({ queryKey: designKeys.all(projectId) }),
  })
  const pressed = useFocusReturn(link.isPending)
  if (page === undefined) return error === null ? null : <ErrorLine error={error} />
  if (page.items.length === 0) return null
  const submit = () => {
    if (chosen === '' || link.isPending) return
    const request = {
      expected_revision: page.revision,
      ops: [{ kind: 'PlanLinkPut' as const, anchor: { kind, id: chosen }, plan: planId }],
    }
    attempt.current = attemptFor(attempt.current, request)
    link.mutate({ ...request, command_id: attempt.current.commandId })
  }
  return (
    <div className="flex flex-wrap items-center gap-2">
      <select aria-label={label} value={chosen} disabled={link.isPending} onChange={(e) => setChosen(e.target.value)}
        className="max-w-full min-w-0 rounded-md border border-input bg-background px-2 py-1 text-xs">
        <option value="">{choose}</option>
        {page.items.map((o) => <option key={o.id} value={o.id}>{o.content.title}</option>)}
      </select>
      <Button type="button" size="sm" variant="outline" disabled={chosen === '' || link.isPending} onClick={(e) => {
        pressed(e.currentTarget)
        submit()
      }}>{t('link')}</Button>
      {link.error !== null && <ErrorLine error={link.error} />}
    </div>
  )
}

function Refusal({ approval: { plan, moved, error } }: { approval: PlanApproval }) {
  const t = useMessages(workflowsMessages)
  if (moved) {
    return (
      <div role="alert" className="text-destructive-foreground">
        <p>{t('changedWhileLooking')}</p>
        {plan.last_edit != null && <p dir="auto" className="text-foreground">{plan.last_edit.summary}</p>}
      </div>
    )
  }
  if (error === null) return null
  const problems =
    error instanceof ApiError && error.problem.kind === 'daemon' ? error.problem.problems : undefined
  if (daemonCode(error) === 'WORKFLOW_VALIDATION_FAILED' && problems !== undefined) {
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
