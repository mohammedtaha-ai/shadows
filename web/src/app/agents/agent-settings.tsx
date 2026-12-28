import { Rich, tr } from '@/i18n'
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
import { AgentEnv } from './agent-env'
import { AgentExtensions } from './agent-extensions'
import { DeleteZone } from './delete-zone'
import { Field, Select, TextArea } from './form-field'
import { providerTitle } from './provider-presets'
import { colorOf } from './character-colors'
import { ColorSwatches } from './color-swatches'
import { OutfitPicker } from './outfit-picker'
import { capabilities } from '@/desktop'
import { useCompanionBinding, refreshCompanionAppearance } from '@/desktop'
import { useOpenSettings } from '@/app/navigation'

export function AgentForm({ slug, onDone }: { slug: string | null; onDone: () => void }) {
  const agent = useQuery(agentsQuery).data?.agents.find(agent => agent.slug === slug)
  return <div className="space-y-6">
    <AgentFields key={slug ?? 'new'} slug={slug} onDone={onDone} />
    {slug !== null && agent && <><AgentExtensions slug={slug} /><AgentEnv slug={slug} /><DeleteAgent slug={slug} name={agent.name} onDone={onDone} /></>}
  </div>
}

function AgentFields({ slug, onDone }: { slug: string | null; onDone: () => void }) {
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
    ? { name: '', provider: first?.slug ?? '', default_model: first?.models[0]?.id ?? '', character_color: colorOf(null).id, outfit: 'default', description: '', engine: 'shadows' }
    : { name: original.name, provider: original.provider, default_model: original.default_model, character_color: colorOf(original.character_color).id, outfit: original.outfit ?? 'default', description: original.description ?? '', engine: original.engine }
  const value = edited ?? initialValue
  const dirty = (['name', 'provider', 'default_model', 'character_color', 'outfit', 'description', 'engine'] as const)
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

  if (providers.error !== null) return <ErrorLine error={providers.error} />
  if (slug !== null && agents.error !== null) return <ErrorLine error={agents.error} />
  if (providers.isPending || (slug !== null && agents.isPending)) return <SkeletonContent label={tr('agents.loadingAgentSettings')} layout="form" />
  if (slug !== null && original === undefined) return null
  if (providers.data === undefined) return null
  if (providers.data.length === 0) {
    return (
      <p className="text-sm text-muted-foreground">
        <Rich text="agents.anAgentNeedsAProviderAddA" parts={{ button: <button type="button" onClick={() => openSettings('providers')} className="text-foreground underline underline-offset-4" /> }} />
      </p>
    )
  }
  return (
    <form onSubmit={submit} className="space-y-4">
      <fieldset disabled={save.isPending} className="grid gap-4">
        <fieldset className="grid gap-2">
          <legend className="mb-2 text-xs text-muted-foreground">{tr('agents.outfit')}</legend>
          <OutfitPicker value={value.outfit ?? 'default'} onChange={id => setEdited({ ...value, outfit: id })} />
        </fieldset>
        <fieldset className="grid gap-2">
          <legend className="mb-2 text-xs text-muted-foreground">{tr('agents.characterColour')}</legend>
          <ColorSwatches value={colorOf(value.character_color).id} disabled={save.isPending} onChange={id => setEdited({ ...value, character_color: id })} />
          <p className="text-xs text-muted-foreground">{!capabilities.companion
            ? tr('agents.aylulWearsThisColourOnTheDesktop')
            : slug !== null && binding?.agent === slug ? tr('agents.aylulWearsThisColourNow')
              : tr('agents.aylulWearsThisColourWhenThisAgent')}</p>
        </fieldset>
        <Field label={tr('agents.name')} hint={slug === null ? tr('agents.itsAddressIsMadeFromTheName') : undefined}>
          <Input aria-label={tr('agents.agentName')} value={value.name} required placeholder="AYLUL"
            onChange={(e) => setEdited({ ...value, name: e.target.value })} />
        </Field>
        <Field label={tr('agents.description')}>
          <Input aria-label={tr('agents.agentDescription')} value={value.description ?? ''} placeholder={tr('agents.mainRoleInOneLineEG')}
            onChange={e => setEdited({ ...value, description: e.target.value })} />
        </Field>
        <Field label={tr('agents.engine')} hint={value.engine === 'shadows'
          ? tr('agents.talksToTheModelItselfAndReads')
          : tr('agents.claudeCodeInTheAgentsOwnFolder')}>
          <Select aria-label={tr('agents.engine')} value={value.engine ?? 'claude_code'}
            onChange={e => setEdited({ ...value, engine: e.target.value as AgentInput['engine'] })}>
            <option value="shadows">{tr('agents.shadows')}</option>
            <option value="claude_code">{tr('agents.claudeCode')}</option>
          </Select>
        </Field>
        <Field label={tr('agents.provider')}>
          <Select aria-label={tr('agents.provider')} value={value.provider}
            onChange={(e) => {
              const next = providers.data.find((p) => p.slug === e.target.value)
              // The default model must be one of the new provider's.
              if (next) setEdited({ ...value, provider: next.slug, default_model: next.models[0]?.id ?? '' })
            }}>
            {providers.data.map((p) => <option key={p.slug} value={p.slug}>{providerTitle(p, presets.data ?? [])}</option>)}
          </Select>
        </Field>
        <Field label={tr('agents.defaultModel')} hint={tr('agents.newConversationsStartOnItEachCan')}>
          <Select aria-label={tr('agents.defaultModel')} value={value.default_model} className="font-mono"
            onChange={(e) => setEdited({ ...value, default_model: e.target.value })}>
            {provider?.models.map(({ id }) => <option key={id} value={id}>{id}</option>)}
          </Select>
        </Field>
        <Field label={tr('agents.instructions')} hint={tr('agents.editInstructionsHereChangesMadeDirectlyTo')}>
          <TextArea aria-label={tr('agents.agentInstructions')} rows={10} value={instructions ?? initialInstructions}
            placeholder={tr('agents.describeItsStyleMethodAndRules')}
            onChange={e => setInstructions(e.target.value)} />
        </Field>
        {save.error !== null && <ErrorLine error={save.error} />}
        {dirty && <p role="status" className="text-xs font-medium text-warning">{tr('agents.unsavedChanges')}</p>}
        <div className="flex items-center gap-3">
          <Button type="submit" disabled={value.provider === '' || value.default_model === ''}>
            {save.isPending ? tr('agents.saving') : slug === null ? tr('agents.createAgent') : tr('agents.saveAgent')}
          </Button>
          <p className="text-xs text-faint-foreground">{tr('agents.changesApplyToNewAndResumedConversations')}</p>
        </div>
      </fieldset>
    </form>
  )
}

export function DeleteAgent({ slug, name, onDone, compact = false }: { slug: string; name: string; onDone: () => void; compact?: boolean }) {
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
      title={tr('agents.deleteAgent')}
      summary={tr('agents.itsConversationsStayReadableAndItsHome')}
      action={tr('agents.delete2', { name })}
      consequence={<><Rich text="agents.itsVariablesAreRemovedAndItsRunning" values={{ slug }} parts={{ code: <code className="font-mono" /> }} /></>}
      pending={remove.isPending}
      error={remove.error}
      onConfirm={() => remove.mutate()}
    />
  )
}
