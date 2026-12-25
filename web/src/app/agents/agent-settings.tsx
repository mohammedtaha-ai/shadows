import { SkeletonContent } from '@/components/ui/skeleton'
// One job: agent editing inside Settings, including scoped environment and deletion.

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { type FormEvent, useRef, useState } from 'react'
import {
  type AgentInput, agentsQuery, deleteAgent, providersQuery, providerPresetsQuery, saveAgent,
} from '@/api/aylul-profiles'
import { type Attempt, attemptFor } from '@/api/command-id'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { ErrorLine } from '../error-line'
import { ReadLine } from '../read-line'
import { AgentEnv } from './agent-env'
import { AgentExtensions } from './agent-extensions'
import { AgentMemory } from './agent-memory'
import { AgentReading } from './agent-reading'
import { DeleteZone } from './delete-zone'
import { Field, Select, TextArea } from './form-field'
import { providerTitle } from './provider-presets'
import { colorOf } from './character-colors'
import { ColorSwatches } from './color-swatches'
import { OutfitPicker } from './outfit-picker'
import { capabilities } from '@/desktop'
import { useCompanionBinding, refreshCompanionAppearance } from '@/desktop'
import { useOpenSettings } from '@/app/navigation'
import { Ltr, useMessages } from '@/i18n'
import { agentsMessages } from './messages'

/** `unsaved`, as `onUnsavedChange` last told it: a correction half written, which saving the agent must not leave. */
export function AgentForm({ slug, onDone, unsaved = false, onUnsavedChange }: {
  slug: string | null
  onDone: () => void
  unsaved?: boolean
  onUnsavedChange?: (unsaved: boolean) => void
}) {
  const agent = useQuery(agentsQuery).data?.agents.find(agent => agent.slug === slug)
  return <div className="space-y-6">
    <AgentFields key={slug ?? 'new'} slug={slug} onDone={() => { if (!unsaved) onDone() }} />
    {slug !== null && agent && <><AgentReading key={`read-${slug}`} slug={slug} /><AgentMemory key={`memory-${slug}`} slug={slug} onUnsavedChange={onUnsavedChange} /><AgentExtensions slug={slug} /><AgentEnv slug={slug} /><DeleteAgent slug={slug} name={agent.name} onDone={onDone} /></>}
  </div>
}

function AgentFields({ slug, onDone }: { slug: string | null; onDone: () => void }) {
  const t = useMessages(agentsMessages)
  const binding = useCompanionBinding()
  const openSettings = useOpenSettings()
  const providers = useQuery(providersQuery)
  const presets = useQuery(providerPresetsQuery)
  const agents = useQuery(agentsQuery)
  const original = agents.data?.agents.find((a) => a.slug === slug)
  const queryClient = useQueryClient()
  const [edited, setEdited] = useState<AgentInput | null>(null)
  const [instructions, setInstructions] = useState<string | null>(null)
  const initialInstructions = original?.instructions ?? ''
  const pending = useRef<Attempt | null>(null)
  const first = providers.data?.[0]
  const initialValue: AgentInput = original === undefined
    ? { name: '', provider: first?.slug ?? '', default_model: first?.models[0]?.id ?? '', character_color: colorOf(null).id, outfit: 'default', description: '' }
    : { name: original.name, provider: original.provider, default_model: original.default_model, character_color: colorOf(original.character_color).id, outfit: original.outfit ?? 'default', description: original.description ?? '' }
  const value = edited ?? initialValue
  const dirty = (['name', 'provider', 'default_model', 'character_color', 'outfit', 'description'] as const)
    .some(key => value[key] !== initialValue[key]) || instructions !== null && instructions !== initialInstructions
  const provider = providers.data?.find((p) => p.slug === value.provider)

  const save = useMutation({
    mutationFn: (input: AgentInput) => {
      pending.current = attemptFor(pending.current, { slug: slug ?? null, input })
      return saveAgent(slug ?? null, pending.current.commandId, input)
    },
    onSuccess: async () => {
      pending.current = null
      setEdited(null)
      if(capabilities.companion && slug !== null && binding?.agent === slug){
        try { await refreshCompanionAppearance() } catch { /* Native polling will refresh later. */ }
      }
      await queryClient.invalidateQueries({ queryKey: agentsQuery.queryKey })
      onDone()
    },
  })
  const submit = (e: FormEvent) => {
    e.preventDefault()
    save.mutate(instructions !== null && instructions !== initialInstructions ? { ...value, instructions } : value)
  }

  // A failed refresh leaves the form, and what was typed in it, where it is.
  const reads = slug === null ? [providers] : [providers, agents]
  if (reads.some(read => read.error !== null && read.data === undefined)) return <ReadLine read={reads} />
  if (providers.isPending || (slug !== null && agents.isPending)) return <SkeletonContent label={t('agentLoading')} layout="form" />
  if (slug !== null && original === undefined) return null
  if (providers.data === undefined) return null
  if (providers.data.length === 0) {
    return (
      <p className="text-sm text-muted-foreground">
        {t('needsProvider')}{' '}
        <button type="button" onClick={() => openSettings('providers')} className="text-foreground underline underline-offset-4">
          {t('addProviderFirst')}
        </button>
      </p>
    )
  }
  return (
    <form onSubmit={submit} className="space-y-4">
      <fieldset disabled={save.isPending} className="grid gap-4">
        <fieldset className="grid gap-2">
          <legend className="mb-2 text-xs text-muted-foreground">{t('outfit')}</legend>
          <OutfitPicker value={value.outfit ?? 'default'} onChange={id => setEdited({ ...value, outfit: id })} />
        </fieldset>
        <fieldset className="grid gap-2">
          <legend className="mb-2 text-xs text-muted-foreground">{t('characterColour')}</legend>
          <ColorSwatches value={colorOf(value.character_color).id} disabled={save.isPending} onChange={id => setEdited({ ...value, character_color: id })} />
          <p className="text-xs text-muted-foreground">{!capabilities.companion
            ? t('colourCompanionNot')
            : slug !== null && binding?.agent === slug ? t('colourNow')
              : t('colourWhen')}</p>
        </fieldset>
        <Field label={t('name')} hint={slug === null ? t('nameHint') : undefined}>
          <Input aria-label={t('agentNameLabel')} dir="auto" value={value.name} required placeholder="AYLUL"
            onChange={(e) => setEdited({ ...value, name: e.target.value })} />
        </Field>
        <Field label={t('description')}>
          <Input aria-label={t('agentDescriptionLabel')} dir="auto" value={value.description ?? ''} placeholder={t('descriptionPlaceholder')}
            onChange={e => setEdited({ ...value, description: e.target.value })} />
        </Field>
        <Field label={t('provider')}>
          <Select aria-label={t('provider')} value={value.provider}
            onChange={(e) => {
              const next = providers.data.find((p) => p.slug === e.target.value)
              // The default model must be one of the new provider's.
              if (next) setEdited({ ...value, provider: next.slug, default_model: next.models[0]?.id ?? '' })
            }}>
            {providers.data.map((p) => <option key={p.slug} value={p.slug}>{providerTitle(p, presets.data ?? [])}</option>)}
          </Select>
        </Field>
        <Field label={t('defaultModel')} hint={t('defaultModelHint')}>
          <Select aria-label={t('defaultModel')} dir="ltr" value={value.default_model} className="font-mono"
            onChange={(e) => setEdited({ ...value, default_model: e.target.value })}>
            {provider?.models.map(({ id }) => <option key={id} value={id}>{id}</option>)}
          </Select>
        </Field>
        <Field label={t('instructions')} hint={t('instructionsHint')}>
          <TextArea aria-label={t('agentInstructionsLabel')} dir="auto" rows={10} value={instructions ?? initialInstructions}
            placeholder={t('instructionsPlaceholder')}
            onChange={e => setInstructions(e.target.value)} />
        </Field>
        {save.error !== null && <ErrorLine error={save.error} />}
        {dirty && <p role="status" className="text-xs font-medium text-warning">{t('unsaved')}</p>}
        <div className="flex items-center gap-3">
          <Button type="submit" disabled={value.provider === '' || value.default_model === ''}>
            {save.isPending ? t('saving') : slug === null ? t('createAgent') : t('saveAgent')}
          </Button>
          <p className="text-xs text-faint-foreground">{t('changesApply')}</p>
        </div>
      </fieldset>
    </form>
  )
}

export function DeleteAgent({ slug, name, onDone, compact = false }: { slug: string; name: string; onDone: () => void; compact?: boolean }) {
  const t = useMessages(agentsMessages)
  const queryClient = useQueryClient()
  const deletion = useRef<Attempt | null>(null)
  const remove = useMutation({
    mutationFn: () => {
      deletion.current = attemptFor(deletion.current, { remove: slug })
      return deleteAgent(slug, deletion.current.commandId)
    },
    onSuccess: async () => {
      deletion.current = null
      await queryClient.invalidateQueries({ queryKey: agentsQuery.queryKey })
      onDone()
    },
  })
  return (
    <DeleteZone
      inline
      compact={compact}
      title={t('deleteAgent')}
      summary={t('deleteAgentSummary')}
      action={t('deleteQuestion', { name })}
      consequence={<>{t('deleteAgentBefore')}<Ltr><code className="font-mono">{slug}</code></Ltr>{t('deleteAgentAfter')}</>}
      pending={remove.isPending}
      error={remove.error}
      onConfirm={() => remove.mutate()}
    />
  )
}
