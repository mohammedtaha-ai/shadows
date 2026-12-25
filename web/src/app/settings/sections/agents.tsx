import { SkeletonContent } from '@/components/ui/skeleton'
import { useQuery } from '@tanstack/react-query'
import { useSearch } from '@tanstack/react-router'
import { useCallback, useState } from 'react'
import { ArrowLeft } from 'lucide-react'
import { agentsQuery, providersQuery, providerPresetsQuery } from '@/api/aylul-profiles'
import { Button } from '@/components/ui/button'
import { providerTitle } from '@/app/agents'
import { ColorDot } from '@/app/agents'
import { capabilities } from '@/desktop'
import { useCompanionBinding } from '@/desktop'
import { AgentForm, DeleteAgent } from '@/app/agents'
import { ErrorLine } from '../../error-line'
import { useOpenSettings } from '@/app/navigation'
import { Ltr, useMessages } from '@/i18n'
import { accountMessages } from '../account-messages'

export function AgentsSection({ onUnsavedChange }: { onUnsavedChange?: (unsaved: boolean) => void }) {
  const [unsaved, setUnsaved] = useState(false)
  const report = useCallback((now: boolean) => { setUnsaved(now); onUnsavedChange?.(now) }, [onUnsavedChange])
  const t = useMessages(accountMessages)
  const binding = useCompanionBinding()
  const agents = useQuery(agentsQuery)
  const providers = useQuery(providersQuery)
  const presets = useQuery(providerPresetsQuery)
  const { agent: slug } = useSearch({ from: '__root__' })
  const open = useOpenSettings()
  const onDone = () => open('agents')
  const live = agents.data?.agents.filter(agent => !agent.deleted)
  const selected = live?.find(agent => agent.slug === slug)
  const failed = [agents, providers].filter(read => read.error !== null)
  const unread = failed.length > 0 && <ErrorLine error={failed[0]!.error!} onRetry={() => { for (const read of failed) void read.refetch() }} />
  if (failed.some(read => read.data === undefined)) return unread
  // After a failed refresh the list, or the form being filled in, stays under the reason.
  if (slug === 'new' || selected) return <div className="space-y-4">
    {unread}
    <Button type="button" variant="ghost" aria-label={t('back')} disabled={unsaved} onClick={onDone}><ArrowLeft aria-hidden className="rtl:-scale-x-100" /></Button>
    <AgentForm key={slug} slug={slug === 'new' ? null : slug!} onDone={onDone}
      unsaved={unsaved} onUnsavedChange={report} />
  </div>
  return <div className="space-y-4">
    {unread}
    {slug && agents.data && <p role="status" className="text-sm text-muted-foreground">{t('agentGone')}</p>}
    <Button type="button" onClick={() => open('agents', 'new')}>{t('newAgent')}</Button>
    {agents.isPending && <SkeletonContent label={t('loadingAgents')} />}
    {live && <ul aria-label={t('savedAgents')} className="divide-y divide-border">
      {live.map(agent => <li key={agent.slug} className="flex flex-wrap items-start gap-3 py-3">
        <span className="flex flex-1 items-center gap-2"><ColorDot id={agent.character_color} /><bdi>{agent.name}</bdi>{capabilities.companion && binding?.agent === agent.slug && <span className="rounded bg-secondary px-1 text-xs">{t('companion')}</span>}</span>
        <span className="text-sm text-muted-foreground"><bdi>{(() => { const provider = providers.data?.find(provider => provider.slug === agent.provider); return provider ? providerTitle(provider, presets.data ?? []) : agent.provider })()}</bdi></span>
        <span className="text-xs text-muted-foreground"><Ltr>{agent.default_model}</Ltr></span>
        <Button type="button" variant="outline" size="sm" onClick={() => open('agents', agent.slug)}>{t('edit')}</Button>
        <DeleteAgent compact slug={agent.slug} name={agent.name} onDone={onDone} />
      </li>)}
    </ul>}
  </div>
}
