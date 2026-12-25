import { SkeletonContent } from '@/components/ui/skeleton'
import { useQuery } from '@tanstack/react-query'
import { ArrowLeft } from 'lucide-react'
import { useEffect, useState } from 'react'
import { providersQuery, providerPresetsQuery } from '@/api/aylul-profiles'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../../error-line'
import { useMessages } from '@/i18n'
import { accountMessages } from '../account-messages'
import { ProviderForm } from '@/app/agents'
import { ProviderPicker } from '@/app/agents'
import { presetOf, providerTitle, presetGroups, type PresetGroup } from '@/app/agents'

export function ProvidersSection({ onUnsavedChange }: { onUnsavedChange?: (unsaved: boolean) => void }) {
  const t = useMessages(accountMessages)
  const providers = useQuery(providersQuery)
  const presets = useQuery(providerPresetsQuery)
  const [step, setStep] = useState<'list' | 'choose' | 'setup'>('list')
  const [slug, setSlug] = useState<string | null>(null)
  const [group, setGroup] = useState<PresetGroup | null>(null)
  const provider = providers.data?.find(item => item.slug === slug) ?? null
  const [dirty, setDirty] = useState(false)
  useEffect(() => {
    onUnsavedChange?.(dirty)
    return () => onUnsavedChange?.(false)
  }, [dirty, onUnsavedChange])
  return <div className="space-y-4">
    {providers.error && <ErrorLine error={providers.error} onRetry={() => void providers.refetch()} />}
    {step !== 'list' && <Button type="button" variant="ghost" aria-label={t('back')} disabled={dirty} onClick={() => setStep(step === 'setup' && slug === null ? 'choose' : 'list')}><ArrowLeft aria-hidden className="rtl:-scale-x-100" /></Button>}
    {step === 'list' && <>
      <Button type="button" onClick={() => { setSlug(null); setStep('choose') }}>{t('addProvider')}</Button>
      {providers.isPending && <SkeletonContent label={t('loadingProviders')} />}
      {providers.data && <ul aria-label={t('savedProviders')} className="divide-y divide-border">
        {providers.data.map(item => {
          const preset = presetOf(presets.data ?? [], item)
          const name = providerTitle(item, presets.data ?? [])
          return <li key={item.slug} className="flex flex-wrap items-center gap-3 py-3">
            <span className="flex-1"><bdi>{name}</bdi></span>
            <span className="text-xs text-muted-foreground">{item.key_set ? t(item.models.length === 1 ? 'modelOne' : 'modelMany', { count: item.models.length }) : t('noKey')}</span>
            <span className="text-xs text-muted-foreground">{item.key_set ? t('connected') : t('notSet')}</span>
            <Button variant="outline" size="sm" disabled={!presets.data} onClick={() => {
              setSlug(item.slug)
              setGroup(presetGroups(presets.data ?? []).find(group => group.name === preset?.name) ?? null)
              setStep('setup')
            }}>{item.key_set ? t('edit') : t('setUp')}</Button>
          </li>
        })}
      </ul>}
    </>}
    {step === 'choose' && <ProviderPicker onChoose={group => { setGroup(group); setStep('setup') }} />}
    {presets.error && <ErrorLine error={presets.error} onRetry={() => void presets.refetch()} />}
    {step === 'setup' && <ProviderForm key={slug ?? group?.name ?? 'custom'} provider={provider} group={group}
      onSaved={() => setStep('list')} onCancel={() => setStep('list')} onDirtyChange={setDirty} />}
  </div>
}
