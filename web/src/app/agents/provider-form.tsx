// One job: the form for one provider — its name, URL, write-only key, models
// and context window, and deleting it.

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { type FormEvent, useEffect, useId, useRef, useState } from 'react'
import {
  type Provider, type ProviderInput, deleteProvider, providersQuery, removeProviderKey,
  saveProvider, testProvider, testSavedProvider,
} from '@/api/aylul-profiles'
import { type Attempt, attemptFor } from '@/api/command-id'
import { ApiError } from '@/api/error'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { useCoreWords } from '../core-words'
import { ErrorLine } from '../error-line'
import { DeleteZone } from './delete-zone'
import { Field } from './form-field'
import type { PresetGroup } from './provider-presets'
import { ProviderModels, type ModelPick } from './provider-models'
import { testLine } from './provider-test'

import { Ltr, useMessages } from '@/i18n'
import { agentsMessages } from './messages'

// Shown only while the field holds text, so adding or clearing the id removes it.
const UNADDED = Symbol('unadded')

/** The input a refusal from Core names, when it names one. */
const refusedField = (error: Error | null) =>
  error instanceof ApiError && error.problem.kind === 'daemon' ? error.problem.field : undefined

/** Why Core refused the key: no key can look like it, the saved one belongs to another address
 * than the one shown, or the saved address could not be read to tell. */
type KeyRefusal = 'unusable' | 'elsewhere' | 'unconfirmed'

export function ProviderForm({ provider, group, onSaved, onCancel, onDirtyChange }: {
  provider: Provider | null
  group: PresetGroup | null
  onSaved: (p: Provider | null) => void
  onCancel: () => void
  // The dialog around the form refuses to close while this reports true.
  onDirtyChange: (dirty: boolean) => void
}) {
  const t = useMessages(agentsMessages)
  const queryClient = useQueryClient()
  const [name, setName] = useState(provider?.name ?? '')
  const [url, setUrl] = useState(provider?.base_url ?? '')
  const [preset, setPreset] = useState(group?.presets.find(preset => preset.id === provider?.preset) ?? group?.presets[0] ?? null)
  const [picked, setPicked] = useState<ModelPick[]>(provider?.models.map(model => ({ id: model.id, contextWindow: model.context_window })) ?? [])
  const [manual, setManual] = useState('')
  const [listed, setListed] = useState<{ id: string; context_window?: number | null }[]>(provider?.models ?? [])
  const [label, setLabel] = useState(provider?.label ?? '')
  const [testedKey, setTestedKey] = useState('')
  const [line, setLine] = useState<ReturnType<typeof testLine> | null>(null)
  const [apiKey, setKey] = useState('')
  const [invalid, setInvalid] = useState<typeof UNADDED | null>(null)
  const core = useCoreWords()
  const [refusedAs, setRefusal] = useState<{ field: string; message: string; key?: KeyRefusal } | null>(null)
  const refusal = refusedAs && { ...refusedAs, message: core.why(refusedAs.message) }
  // When the providers were last read, while a read asked for since Core refused the saved key
  // has failed: until a later one succeeds, the address that key belongs to is not known.
  const [unreadSince, setUnreadSince] = useState<number | null>(null)
  // A key left the form because its address changed; said until another is typed.
  const [keyDropped, setKeyDropped] = useState(false)
  const keyNoteId = useId()
  const pending = useRef<Attempt | null>(null)
  const keyRemoval = useRef<Attempt | null>(null)
  const deletion = useRef<Attempt | null>(null)
  // Set at once, before a render can disable the buttons, so a second click sends nothing.
  const saving = useRef(false)
  const asked = useRef<AbortController | null>(null)
  const refresh = () => queryClient.invalidateQueries({ queryKey: providersQuery.queryKey })

  const key = apiKey || testedKey
  const shown = preset ? preset.base_url : url.trim()
  // Only watched: the page around the form is what reads it.
  const list = useQuery({ ...providersQuery, enabled: false })
  const unconfirmed = unreadSince !== null && list.dataUpdatedAt === unreadSince
  const elsewhere = provider !== null && (shown !== provider.base_url || refusal?.key === 'elsewhere')
  const keyHeld = provider?.key_set === true && !elsewhere && !unconfirmed
  const needsKey = provider?.key_set === true && !keyHeld && key === ''

  /** Says why the key was refused. When the saved one was, another form may have moved its
   * address, so that is read again first. The answer itself is asked: `provider` is drawn from it
   * a moment later, and until then the key field would give the wrong reason. */
  const refuseKey = async (message: string, sent: string, by: 'save' | 'test', current = () => true) => {
    let why: KeyRefusal = 'unusable'
    if (sent === '') {
      await refresh()
      const read = queryClient.getQueryState(providersQuery.queryKey)
      const failed = read === undefined || read.isInvalidated
      if (failed) setUnreadSince(read?.dataUpdatedAt ?? 0)
      // A save that sends no key is refused on it for the address alone.
      if (by === 'save') why = 'elsewhere'
      else if (failed) why = 'unconfirmed'
      else if (read.data?.find(item => item.slug === provider?.slug)?.base_url !== shown) why = 'elsewhere'
    }
    if (current()) setRefusal({ field: 'api_key', message, key: why })
  }

  const save = useMutation({
    mutationFn: (input: ProviderInput) => {
      const slug = provider?.slug ?? null
      pending.current = attemptFor(pending.current, { slug, input, key })
      return saveProvider(slug, pending.current.commandId, input, key === '' ? null : key)
    },
    onSuccess: async (saved) => {
      // The key is never shown again, so the field empties once it is stored.
      setKey(''); setTestedKey('')
      pending.current = null
      await refresh()
      onSaved(saved)
    },
    onError: async (error) => {
      if (error instanceof ApiError && error.problem.kind === 'daemon' && error.problem.code === 'PROFILE_INVALID') pending.current = null
      const field = refusedField(error)
      if (field === 'api_key') await refuseKey(error.message, key, 'save')
      else if (field) setRefusal({ field, message: error.message })
    },
    onSettled: () => { saving.current = false },
  })
  const removeKey = useMutation({
    mutationFn: (slug: string) => {
      keyRemoval.current = attemptFor(keyRemoval.current, { removeKey: slug })
      return removeProviderKey(slug, keyRemoval.current.commandId)
    },
    onSuccess: async () => {
      keyRemoval.current = null
      await refresh()
      clearRefusal('api_key')
    },
  })
  const remove = useMutation({
    mutationFn: (slug: string) => {
      deletion.current = attemptFor(deletion.current, { remove: slug })
      return deleteProvider(slug, deletion.current.commandId)
    },
    onSuccess: async () => {
      deletion.current = null
      await refresh()
      onSaved(null)
    },
  })

  const test = useMutation({
    mutationFn: ({ key, stop }: { key: string; stop: AbortController }) => {
      const address = preset ? { preset: preset.id } : { base_url: url }
      return provider
        ? testSavedProvider(provider.slug, { ...address, ...(key !== '' && { api_key: key }) }, stop.signal)
        : testProvider({ ...address, api_key: key }, stop.signal)
    },
    // An answer counts only while its address and key are still the form's.
    onSuccess: (outcome, { key, stop }) => {
      if (asked.current !== stop) return
      setLine(testLine(outcome, group?.name ?? name, t))
      setListed(outcome.ok && outcome.listed ? outcome.models : [])
      if (outcome.ok) { setTestedKey(key); setKey('') }
    },
    onError: async (error, { key, stop }) => {
      if (refusedField(error) === 'api_key') await refuseKey(error.message, key, 'test', () => asked.current === stop)
    },
    onSettled: (_outcome, _error, { stop }) => { if (asked.current === stop) asked.current = null },
  })
  const startTest = () => {
    if (asked.current !== null || saving.current) return
    asked.current = new AbortController()
    setLine(null)
    clearRefusal('api_key')
    test.mutate({ key, stop: asked.current })
  }
  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (saving.current || asked.current !== null || needsKey) return
    if (manual !== '') return setInvalid(UNADDED)
    setInvalid(null)
    setRefusal(null)
    saving.current = true
    save.mutate({ ...(preset ? { preset: preset.id } : { preset: null, name, base_url: url }), label: label.trim() || null,
      models: picked.map(model => ({ id: model.id, ...(model.contextWindow != null && { context_window: model.contextWindow }) })) })
  }
  const [initial] = useState(() => JSON.stringify([name, url, preset?.id ?? null, picked, label]))
  // A successful test moves the typed key out of the field into testedKey, still unsaved.
  const dirty = apiKey !== '' || testedKey !== '' || manual !== '' || JSON.stringify([name, url, preset?.id ?? null, picked, label]) !== initial
  useEffect(() => {
    onDirtyChange(dirty)
    return () => onDirtyChange(false)
  }, [dirty, onDirtyChange])
  const busy = save.isPending || removeKey.isPending || remove.isPending || test.isPending
  const clearRefusal = (field: string) => setRefusal(current => current?.field === field ? null : current)
  /** Forgets the last test, and ends the one under way. */
  const credentialsChanged = () => {
    asked.current?.abort()
    asked.current = null
    test.reset()
    setTestedKey(''); setLine(null); setListed([])
    clearRefusal('api_key')
  }
  /** A tested key, or one being tested, stays with the address it was sent to. */
  const addressChanged = () => {
    if (key !== '' && (testedKey !== '' || asked.current !== null)) { setKey(''); setKeyDropped(true) }
    credentialsChanged()
  }
  const changeModels = (models: ModelPick[]) => {
    setRefusal(current => {
      if (!current) return null
      if (current.field === 'models') return null
      const match = /^models\[(\d+)\]\.(id|context_window)$/.exec(current.field)
      if (!match) return current
      const index = Number(match[1])
      const previous = picked[index]
      if (!previous) return null
      const nextIndex = models.indexOf(previous)
      if (nextIndex >= 0) return { ...current, field: `models[${nextIndex}].${match[2]}` }
      const next = models[index]
      return models.length === picked.length && next && previous.id === next.id && match[2] === 'id' ? current : null
    })
    setPicked(models)
  }
  const modelRefusal = refusal && /^models\[(\d+)\]\.(id|context_window)$/.exec(refusal.field)
  const keyRefused = refusal?.field === 'api_key'
  const askAgain = needsKey && unconfirmed && refusal?.key !== 'elsewhere'
  const keyNote = askAgain ? t('keyUnconfirmed') : needsKey ? t('keyElsewhere') : refusal?.key === 'unusable' ? t('keyUnusable')
    : keyDropped && key === '' && !keyHeld ? t('keyDropped') : null
  const knownRefusal = refusal && (['models', 'label', 'api_key', ...(!group ? ['name', 'base_url'] : [])].includes(refusal.field) || (modelRefusal && Number(modelRefusal[1]) < picked.length))

  return (
    <div className="space-y-8">
      <form onSubmit={submit} noValidate className="space-y-4">
        <fieldset disabled={busy} className="grid gap-4">
          {group ? <h3 className="font-medium"><Ltr>{group.name}</Ltr></h3> : <Field label={t('name')}>
            <Input aria-label={t('providerNameLabel')} dir="auto" value={name} required placeholder="MiniMax"
              onChange={(e) => { setName(e.target.value); clearRefusal('name') }} />
            {refusal?.field === 'name' && <p role="alert">{refusal.message}</p>}
          </Field>}
          {group && group.presets.length > 1 && <fieldset aria-label={t('region')} role="radiogroup" className="flex gap-4">
            <legend className="mb-2 text-sm">{t('region')}</legend>
            {group.presets.map(item => <label key={item.id} className="flex gap-2 text-sm">
              <input type="radio" name="provider-region" aria-label={item.region === 'china' ? t('regionChina') : t('regionInternational')} checked={preset?.id === item.id} onChange={() => { setPreset(item); addressChanged() }} />
              {item.region === 'china' ? t('regionChina') : t('regionInternational')}
            </label>)}
          </fieldset>}
          {!group && <Field label={t('url')} hint={t('urlHint')}>
            <Input aria-label={t('providerUrlLabel')} type="url" dir="ltr" value={url} required
              placeholder="https://api.example.com/anthropic" className="font-mono"
              onChange={(e) => { setUrl(e.target.value); clearRefusal('base_url'); addressChanged() }} />
            {/\/v1\/*$/u.test(url.trim()) && <p role="status" className="text-sm text-warning">{t('repeatedVersion')}</p>}
            {refusal?.field === 'base_url' && <p role="alert">{refusal.message}</p>}
          </Field>}
          <Field label={t('label')} hint={t('labelHint')}>
            <Input aria-label={t('label')} dir="auto" value={label} onChange={event => { setLabel(event.target.value); clearRefusal('label') }} />
            {refusal?.field === 'label' && <p role="alert">{refusal.message}</p>}
          </Field>
          <Field
            label={keyHeld ? t('apiKeySaved') : t('apiKey')}
            hint={t('apiKeyHint')}
          >
            <div className="flex gap-2">
              <Input aria-label={t('apiKey')} type="password" dir="ltr" autoComplete="new-password" value={apiKey}
                placeholder={keyHeld ? '••••••••' : ''}
                aria-invalid={keyNote !== null || undefined} aria-describedby={keyNote === null ? undefined : keyNoteId}
                onChange={(e) => { setKey(e.target.value); setKeyDropped(false); credentialsChanged() }} />
              <Button type="button" variant="outline" disabled={key === '' && !keyHeld} onClick={startTest}>{t('testConnection')}</Button>
              {provider?.key_set === true && (
                <Button type="button" variant="outline" size="sm" className="h-8"
                  onClick={() => removeKey.mutate(provider.slug)}>
                  {t('removeKey')}
                </Button>
              )}
            </div>
            {keyNote !== null && <p id={keyNoteId} role={keyRefused ? 'alert' : 'status'} className="text-xs text-destructive-foreground">{keyNote}</p>}
            {askAgain && <Button type="button" variant="outline" size="sm" className="justify-self-start" disabled={list.isFetching} onClick={() => void refresh()}>{t('checkAgain')}</Button>}
          </Field>
          {line && <p role={line.kind === 'error' ? 'alert' : 'status'}>{line.text}</p>}
          {test.error && refusedField(test.error) !== 'api_key' && <ErrorLine error={test.error} />}
          <ProviderModels listed={listed} picked={picked} onChange={changeModels} manual={manual} refusal={refusal}
            onManualChange={value => { setManual(value); if (invalid === UNADDED) setInvalid(null) }} />
          {invalid !== null && <p role="alert" className="text-xs text-destructive-foreground">{t('unadded')}</p>}
          {refusal && !knownRefusal && <p role="alert">{refusal.message}</p>}
          {save.error !== null && !refusedField(save.error) && <ErrorLine error={save.error} />}
          {removeKey.error !== null && <ErrorLine error={removeKey.error} />}
          <div className="flex items-center gap-3">
            <Button type="submit" disabled={needsKey}>{save.isPending ? t('saving') : provider ? t('saveProvider') : t(picked.length === 1 ? 'addModelOne' : 'addModels', { count: picked.length })}</Button>
            <Button type="button" variant="outline" onClick={onCancel}>{t('cancel')}</Button>
            {dirty && <p role="status" className="text-xs text-destructive-foreground">{t('unsavedOrCancel')}</p>}
            <p className="text-xs text-faint-foreground">{t('changesApply')}</p>
          </div>
        </fieldset>
      </form>
      {provider !== null && (
        <DeleteZone
          inline
          title={t('deleteProvider')}
          summary={t('deleteProviderSummary')}
          action={t('deleteQuestion', { name: provider.name })}
          consequence={t('deleteProviderConsequence')}
          pending={remove.isPending}
          error={remove.error}
          onConfirm={() => remove.mutate(provider.slug)}
        />
      )}
    </div>
  )
}
