import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import { useRef, useState } from 'react'
import { attemptFor, type Attempt } from '@/api/command-id'
import { conversationRolesQuery, roleAppearance } from '@/api/conversation-roles'
import { harnessesQuery } from '@/api/harnesses'

import { startDesignSession, threadsQuery, type ThreadEntry } from '@/api/threads'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { useCoreWords } from '../core-words'
import { ErrorLine } from '../error-line'
import { ReadLine } from '../read-line'
import { conversationMessages } from './conversation-messages'
import { RoleIcon } from '../role-icon'
import { useSettingNames } from '@/app/setting-names'

export function DesignSessionCard({ projectId, entry }: { projectId: string; entry: ThreadEntry }) {
  const t = useMessages(conversationMessages)
  const offer = entry.card
  if (typeof offer?.offer_id !== 'string' || typeof offer.parent_thread_id !== 'string' || !Array.isArray(offer.screens)) return null
  if (offer.parent_thread_id !== entry.thread_id) {
    return <Link className="text-sm text-primary underline" to="/projects/$projectId/threads/$threadId"
      params={{ projectId, threadId: offer.parent_thread_id }}>{t('openOriginal')}</Link>
  }
  return <Offer projectId={projectId} parent={entry.thread_id} offerId={offer.offer_id} screens={offer.screens} />
}

function Offer({ projectId, parent, offerId, screens }: {
  projectId: string; parent: string; offerId: string; screens: unknown[]
}) {
  const t = useMessages(conversationMessages)
  const names = useSettingNames()
  const core = useCoreWords()
  const client = useQueryClient()
  const navigate = useNavigate()
  const attempt = useRef<Attempt | null>(null)
  const [selected, setSelected] = useState('')
  const harnesses = useQuery(harnessesQuery)
  const listing = useQuery(threadsQuery(projectId))
  const { data: catalog } = useQuery(conversationRolesQuery(projectId))
  const look = roleAppearance(catalog, 'ui_ux', t('uiuxSession'))
  const role = { ...look, label: names.name('role', look.role, look.label) }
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
    <section className="surface-panel space-y-3 rounded-xl p-4" aria-label={t('uiuxSession')}>
      <h3 className="flex items-center gap-2 text-sm font-medium"><RoleIcon {...role} />{t('uiuxSession')}</h3>
      <ul className="flex flex-wrap gap-x-3 gap-y-1 text-xs text-muted-foreground">
        {screens.map(value => {
          if (typeof value !== 'object' || value === null || !('id' in value) || !('revision' in value)) return null
          if (typeof value.id !== 'string' || typeof value.revision !== 'number') return null
          const task = 'task' in value ? value.task : null
          return <li key={value.id}>{value.id} · r{value.revision}
            {task && typeof task === 'object' && 'task' in task && typeof task.task === 'number'
              ? ' · T' + task.task + ('workflow_revision' in value && value.workflow_revision != null ? ' · ' + t('draft') : ' · ' + t('frozen')) : null}
          </li>
        })}
      </ul>
      {child ? (
        <Link className="text-sm text-primary underline" to="/projects/$projectId/threads/$threadId"
          params={{ projectId, threadId: child.id }}>
          {t('openDesigner', { name: child.harness === 'codex' ? 'Codex' : 'Claude' })}
        </Link>
      ) : (
        <div className="flex flex-wrap items-center gap-2">
          <select aria-label={t('designerHarness')} className="rounded-md border border-input bg-card p-2 text-sm"
            value={harness} disabled={start.isPending} onChange={event => setSelected(event.target.value)}>
            <option value="" disabled>{t('chooseDesigner')}</option>
            {choices.map(choice => (
              <option key={choice.kind} value={choice.kind} disabled={!offered(choice.kind)}>
                {choice.kind === 'codex' ? 'Codex' : 'Claude Code'}
              </option>
            ))}
          </select>
          <Button size="sm" disabled={!offered(harness) || listing.data === undefined || start.isPending}
            onClick={() => start.mutate(harness)}>
            {t('startSession')}
          </Button>
          <p className="basis-full text-xs text-muted-foreground">
            {t('designerNote')}
          </p>
        </div>
      )}
      {!child && linked?.filter(h => !h.available).map(h =>
        <p key={h.kind} dir="auto" className="text-xs text-muted-foreground">{h.kind === 'codex' ? 'Codex' : 'Claude Code'} · {h.reason == null ? null : core.why(h.reason)}</p>)}
      {!child && <ReadLine read={[harnesses, listing, roles]} unread={t('designerUnread')} />}
      {start.error && <ErrorLine error={start.error} />}
    </section>
  )
}

export function DesignSessionMessage({ projectId, entry }: { projectId: string; entry: ThreadEntry }) {
  const names = useSettingNames()
  const t = useMessages(conversationMessages)
  const card = entry.card
  const { data: catalog } = useQuery(conversationRolesQuery(projectId))
  const isPlanner = card?.sender === 'Planner'
  const look = isPlanner ? roleAppearance(catalog, 'planner', t('planner')) : roleAppearance(catalog, 'ui_ux', t('uiuxDesigner'))
  const role = { ...look, label: names.name('role', look.role, look.label) }
  return (
    <div className="surface-panel space-y-1 rounded-lg p-3 text-sm">
      <p className="flex items-center gap-2 text-xs font-medium text-muted-foreground"><RoleIcon {...role} />{role.label}</p>
      <p dir="auto" className="whitespace-pre-wrap">{entry.body}</p>
      {typeof card?.source_thread_id === 'string' && typeof card?.source_ordinal === 'number' && (
        <Link className="text-xs text-primary underline" to="/projects/$projectId/threads/$threadId"
          params={{ projectId, threadId: card.source_thread_id }} hash={`entry-${card.source_ordinal}`}>
          {t('openSource')}
        </Link>
      )}
    </div>
  )
}
