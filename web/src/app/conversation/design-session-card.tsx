import { said, tr } from '@/i18n'
import { Quotable } from '@/app/quote'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import { useRef, useState } from 'react'
import { attemptFor, type Attempt } from '@/api/command-id'
import { conversationRolesQuery, roleAppearance } from '@/api/conversation-roles'
import { harnessesQuery } from '@/api/harnesses'

import { startDesignSession, threadsQuery, type ThreadEntry } from '@/api/threads'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../error-line'
import { RoleIcon } from '../role-icon'

export function DesignSessionCard({ projectId, entry }: { projectId: string; entry: ThreadEntry }) {
  const offer = entry.card
  if (typeof offer?.offer_id !== 'string' || typeof offer.parent_thread_id !== 'string' || !Array.isArray(offer.screens)) return null
  if (offer.parent_thread_id !== entry.thread_id) {
    return <Link className="text-sm text-primary underline" to="/projects/$projectId/threads/$threadId"
      params={{ projectId, threadId: offer.parent_thread_id }}>{tr('conversation.openOriginalPlannerForThisDesignOffer')}</Link>
  }
  return <Offer projectId={projectId} parent={entry.thread_id} offerId={offer.offer_id} screens={offer.screens} />
}

function Offer({ projectId, parent, offerId, screens }: {
  projectId: string; parent: string; offerId: string; screens: unknown[]
}) {
  const client = useQueryClient()
  const navigate = useNavigate()
  const attempt = useRef<Attempt | null>(null)
  const [selected, setSelected] = useState('')
  const harnesses = useQuery(harnessesQuery)
  const listing = useQuery(threadsQuery(projectId))
  const { data: catalog } = useQuery(conversationRolesQuery(projectId))
  const role = roleAppearance(catalog, 'ui_ux', tr('conversation.uiUxDesignSession'))
  const child = listing.data?.find(thread => thread.design_offer_id === offerId)
  const choices = (harnesses.data ?? []).filter(harness =>
    harness.kind === 'codex' || harness.kind === 'claude-code')
  const roles = useQuery({ ...conversationRolesQuery(projectId, offerId), enabled: !child })
  const linked = roles.data?.roles.find(r => r.id === 'ui_ux')?.harnesses.filter(h => h.entry_mode === 'linked')
  const offered = (kind: string) => linked?.some(h => h.kind === kind && h.available) === true
  const harness = selected || choices.find(choice => offered(choice.kind))?.kind || ''
  const start = useMutation({
    mutationFn: (choice: string) => {
      attempt.current = attemptFor(attempt.current, { offerId, harness: choice })
      return startDesignSession(projectId, parent, attempt.current.commandId, offerId, choice)
    },
    onSuccess: async thread => {
      attempt.current = null
      await client.invalidateQueries({ queryKey: threadsQuery(projectId).queryKey, exact: true })
      await navigate({
        to: '/projects/$projectId/threads/$threadId',
        params: { projectId, threadId: thread.id },
      })
    },
  })

  return (
    <section className="surface-panel space-y-3 rounded-xl p-4" aria-label={tr('conversation.uiUxDesignSession')}>
      <h3 className="flex items-center gap-2 text-sm font-medium"><RoleIcon {...role} />{tr('conversation.uiUxDesignSession')}</h3>
      <ul className="flex flex-wrap gap-x-3 gap-y-1 text-xs text-muted-foreground">
        {screens.map(value => {
          if (typeof value !== 'object' || value === null || !('id' in value) || !('revision' in value)) return null
          if (typeof value.id !== 'string' || typeof value.revision !== 'number') return null
          const task = 'task' in value ? value.task : null
          return <li key={value.id}>{value.id} · r{value.revision}
            {task && typeof task === 'object' && 'task' in task && typeof task.task === 'number'
              ? ' · T' + task.task + ('workflow_revision' in value && value.workflow_revision != null ? ` · ${tr('conversation.taskDraft')}` : ` · ${tr('conversation.taskFrozen')}`) : null}
          </li>
        })}
      </ul>
      {child ? (
        <Link className="text-sm text-primary underline" to="/projects/$projectId/threads/$threadId"
          params={{ projectId, threadId: child.id }}>
          {child.harness === 'codex' ? tr('conversation.openCodexDesigner') : tr('conversation.openClaudeDesigner')}
        </Link>
      ) : (
        <div className="flex flex-wrap items-center gap-2">
          <select aria-label={tr('conversation.designerHarness')} className="rounded-md border border-input bg-card p-2 text-sm"
            value={harness} disabled={start.isPending} onChange={event => setSelected(event.target.value)}>
            <option value="" disabled>{tr('conversation.chooseADesigner')}</option>
            {choices.map(choice => (
              <option key={choice.kind} value={choice.kind} disabled={!offered(choice.kind)}>
                {choice.kind === 'codex' ? 'Codex' : 'Claude Code'}
              </option>
            ))}
          </select>
          <Button size="sm" disabled={!offered(harness) || start.isPending}
            onClick={() => start.mutate(harness)}>
            {tr('conversation.startUiUxDesignSession')}
          </Button>
          <p className="basis-full text-xs text-muted-foreground">
            {tr('conversation.chooseTheDesignersModelAndEffortIn')}
          </p>
        </div>
      )}
      {!child && linked?.filter(h => !h.available).map(h =>
        <p key={h.kind} className="text-xs text-muted-foreground">{h.kind} · {said(h.reason ?? '')}</p>)}
      {!child && roles.error && <ErrorLine error={roles.error} />}
      {start.error && <ErrorLine error={start.error} />}
    </section>
  )
}

export function DesignSessionMessage({ projectId, entry }: { projectId: string; entry: ThreadEntry }) {
  const card = entry.card
  const { data: catalog } = useQuery(conversationRolesQuery(projectId))
  const isPlanner = card?.sender === 'Planner'
  const role = isPlanner ? roleAppearance(catalog, 'planner', tr('conversation.planner')) : roleAppearance(catalog, 'ui_ux', tr('conversation.uiUxDesigner'))
  return (
    <div className="surface-panel space-y-1 rounded-lg p-3 text-sm">
      <p className="flex items-center gap-2 text-xs font-medium text-muted-foreground"><RoleIcon {...role} />{role.label}</p>
      <Quotable who={role.label}><p dir="auto" className="whitespace-pre-wrap">{entry.body}</p></Quotable>
      {typeof card?.source_thread_id === 'string' && typeof card?.source_ordinal === 'number' && (
        <Link className="text-xs text-primary underline" to="/projects/$projectId/threads/$threadId"
          params={{ projectId, threadId: card.source_thread_id }} hash={`entry-${card.source_ordinal}`}>
          {tr('conversation.openSourceMessage')}
        </Link>
      )}
    </div>
  )
}
