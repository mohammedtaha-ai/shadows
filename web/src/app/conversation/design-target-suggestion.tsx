import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useRef, useState, useContext } from 'react'
import { attemptFor, type Attempt } from '@/api/command-id'
import { designTargetsQuery, dismissSuggestion, refreshDesignScope, type ScreenScope } from '@/api/design-targets'
import { threadsQuery, type ThreadEntry } from '@/api/threads'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { useCoreWords } from '../core-words'
import { ErrorLine } from '../error-line'
import { ReadLine } from '../read-line'
import { conversationMessages } from './conversation-messages'
import { ScopeList } from './design-targets'
import { DesignerRunning, useScopeBusy, useScopeWrite } from './design-scope'

function isScope(value: unknown): value is ScreenScope {
  if (!value || typeof value !== 'object' || !('screen' in value)) return false
  const s = value.screen
  return !!s && typeof s === 'object' && 'id' in s && typeof s.id === 'string' &&
    'revision' in s && typeof s.revision === 'number'
}

function Candidate({ projectId, candidate, checked, toggle }: {
  projectId: string; candidate: ScreenScope; checked: boolean; toggle: () => void
}) {
  const t = useMessages(conversationMessages)
  const core = useCoreWords()
  const { screen, task } = candidate
  const page = useQuery(designTargetsQuery(projectId, { screen_id: screen.id, ...task }))
  const target = page.data?.items.find(item => item.screen.id === screen.id)
  const ready = target?.eligible && target.screen.revision === screen.revision
  return <div>
    <label className="flex items-center gap-2 py-1">
      <input type="checkbox" disabled={!ready && !checked} checked={checked} onChange={toggle} />
      <bdi>{target?.name}</bdi> {screen.id} · r{screen.revision}{task && ' · T' + task.task}
      {!ready && page.data !== undefined && <span>{target?.reason == null ? t('reviewScreen') : core.why(target.reason)}</span>}
    </label>
    <ReadLine narrow read={page} unread={t('screenUnread')} />
  </div>
}

export function DesignTargetSuggestion({ entry, projectId }: { entry: ThreadEntry; projectId: string }) {
  const t = useMessages(conversationMessages)
  const running = useContext(DesignerRunning)
  const card = entry.card
  const thread = useQuery(threadsQuery(projectId)).data?.find(item => item.id === entry.thread_id)
  const [checked, setChecked] = useState<string[]>([])
  const [resolved, setResolved] = useState<string>()
  const cache = useQueryClient()
  const busy = useScopeBusy(entry.thread_id, running)
  const save = useScopeWrite(projectId, entry.thread_id)
  const key = useRef<Attempt | null>(null)
  const dismiss = useMutation({
    mutationFn: () => {
      key.current = attemptFor(key.current, entry.id)
      return dismissSuggestion(entry.thread_id, entry.id, key.current.commandId)
    },
    onSuccess: () => setResolved('dismissed'),
    onSettled: () => refreshDesignScope(cache, projectId, entry.thread_id),
  })
  if (!card || !thread || thread.design_origin !== 'standalone' || card.source_thread_id !== thread.id ||
      !Array.isArray(card.candidates) || typeof card.base_scope_revision !== 'number') return <p dir="auto">{entry.body}</p>
  const candidates = card.candidates.filter(isScope)
  const chosen = candidates.filter(c => checked.includes(c.screen.id))
  const status = resolved ?? card.status
  const stale = card.base_scope_revision !== thread.scope_revision
  const pending = save.isPending || dismiss.isPending
  return <section aria-label={t('suggestedScreens')} className="surface-panel space-y-2 rounded-xl p-3 text-sm">
    <strong>{t('suggestedScreens')}</strong>
    <p dir="auto">{entry.body}</p>
    {status !== 'pending' ? <p>{t(status === 'dismissed' ? 'suggestionDismissed' : status === 'confirmed' ? 'suggestionConfirmed' : 'suggestionStatus', { status: String(status) })}</p> : <>
      <ScopeList targets={thread.targets} />
      {stale && <p role="status">{t('selectionChanged')}</p>}
      <fieldset disabled={busy || stale || pending}>
        {candidates.map(c => <Candidate key={c.screen.id} projectId={projectId} candidate={c}
          checked={checked.includes(c.screen.id)}
          toggle={() => setChecked(ids => ids.includes(c.screen.id) ? ids.filter(id => id !== c.screen.id) : [...ids, c.screen.id])} />)}
        <Button size="sm" disabled={!chosen.length} onClick={() =>
          save.mutate({ revision: Number(card.base_scope_revision), targets: [...thread.targets, ...chosen], suggestion: entry.id },
            { onSuccess: () => setResolved('confirmed') })}>{t('confirmSelection')}</Button>
        <Button size="sm" variant="ghost" onClick={() => dismiss.mutate()}>{t('dismiss')}</Button>
      </fieldset>
      {save.error && <ErrorLine error={save.error} />}
      {dismiss.error && <ErrorLine error={dismiss.error} />}
    </>}
  </section>
}
