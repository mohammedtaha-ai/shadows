// One job: who hears the person and who reads replies aloud, and each provider's settings.
import { Rich, tr, shipped } from '@/i18n'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useEffect, useState } from 'react'
import {
  audioModelsQuery, chooseSpeech, removeSpeechKey, saveSpeechProvider, setSpeechKey, type Speech, speechQuery,
  type SpeechProvider, type SpeechProviderId, testSpeechProvider,
} from '@/api/speech'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { SkeletonContent } from '@/components/ui/skeleton'
import { say, stopSpeaking, useSpeaking } from '@/app/voice'
import { ErrorLine } from '../../error-line'
import { LiveVoiceSettings } from './live-voice'
import { AudioModels } from './audio-models'

const HINTS: Record<SpeechProviderId, string> = {
  groq: tr('settings.fastAndInexpensiveGetAKeyAt'),
  openai: tr('settings.aKeyFromPlatformOpenaiComBilled'),
  elevenlabs: tr('settings.theMostNaturalArabicVoicesAKey'),
  minimax: tr('settings.hearsAndSpeaksArabicAndEnglishA'),
  local: tr('settings.runsOnThisMachineAndKeepsYour'),
}

const select = 'h-8 w-full rounded-lg border border-input bg-input-background px-2 text-sm text-foreground outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50'

export function VoiceSection({ onUnsavedChange }: { onUnsavedChange?: (unsaved: boolean) => void }) {
  const client = useQueryClient()
  const speech = useQuery(speechQuery)
  const [open, setOpen] = useState<SpeechProviderId | null>(null)
  const put = (next: Speech) => client.setQueryData(speechQuery.queryKey, next)
  const choose = useMutation({
    mutationFn: ({ listen, speak }: { listen: SpeechProviderId | null; speak: string }) => chooseSpeech(listen, speak),
    onSuccess: put,
  })
  if (speech.error !== null) return <ErrorLine error={speech.error} onRetry={() => void speech.refetch()} />
  if (speech.data === undefined) return <SkeletonContent label={tr('settings.loadingVoiceSettings')} />
  const { providers } = speech.data
  const listen = speech.data.listen ?? null
  const speak = speech.data.speak ?? null
  const ready = providers.filter(provider => provider.ready)
  return (
    <div className="space-y-5">
      {/* An older service answers without the live voice. */}
      {speech.data.live && <LiveVoiceSettings live={speech.data.live} select={select} onSpeech={put} onUnsavedChange={open === null ? onUnsavedChange : undefined} />}
      {ready.length === 0 ? (
        <div className="space-y-2 rounded-xl border border-accent-line/35 bg-accent/10 p-4 text-sm">
          <p className="font-medium">{tr('settings.dictationNeedsASpeechProvider')}</p>
          <p className="text-muted-foreground">{tr('settings.repliesCanAlreadyBeReadAloudWith2')}</p>
          <ol className="list-decimal space-y-1 ps-5 text-muted-foreground">
            <li>{tr('settings.pasteAGroqKeyConsoleGroqCom')}</li>
            <li><Rich text="settings.orRunALocalServerThenSave" parts={{ code: <code dir="ltr" className="rounded bg-muted px-1.5 py-0.5 font-mono text-xs text-foreground" /> }} /></li>
          </ol>
        </div>
      ) : (
        <div className="grid gap-3 sm:grid-cols-2">
          <label className="space-y-1.5 text-sm">
            <span className="font-medium">{tr('settings.hearsYou')}</span>
            <select className={select} value={listen ?? ''} disabled={choose.isPending}
              onChange={event => choose.mutate({ listen: event.target.value as SpeechProviderId, speak: speak ?? 'browser' })}>
              {ready.map(provider => <option key={provider.id} value={provider.id}>{shipped(`speech-${provider.id}`, provider.label)}</option>)}
            </select>
          </label>
          <label className="space-y-1.5 text-sm">
            <span className="font-medium">{tr('settings.readsAloud')}</span>
            <select className={select} value={speak ?? 'browser'} disabled={choose.isPending}
              onChange={event => { stopSpeaking(); choose.mutate({ listen, speak: event.target.value }) }}>
              <option value="browser">{tr('settings.thisDevicesOwnVoice')}</option>
              {ready.map(provider => <option key={provider.id} value={provider.id}>{shipped(`speech-${provider.id}`, provider.label)}</option>)}
            </select>
          </label>
        </div>
      )}
      {choose.error !== null && <ErrorLine error={choose.error} />}
      <p className="text-xs text-muted-foreground">
        {tr('settings.aClaudeSubscriptionCannotPowerVoice')}
      </p>
      <ul aria-label={tr('settings.speechProviders')} className="space-y-2">
        {[...providers].sort((a, b) => ORDER.indexOf(a.id) - ORDER.indexOf(b.id)).map(provider => (
          <li key={provider.id} className="rounded-xl border border-border">
            <button type="button" aria-expanded={open === provider.id}
              disabled={open !== null && open !== provider.id}
              onClick={() => setOpen(open === provider.id ? null : provider.id)}
              className="flex w-full items-center gap-3 rounded-xl px-4 py-3 text-start outline-none focus-visible:ring-3 focus-visible:ring-ring/50 disabled:opacity-60">
              <span className="min-w-0 flex-1">
                <span className="block text-sm font-semibold">{shipped(`speech-${provider.id}`, provider.label)}</span>
                <span className="block text-xs text-muted-foreground">{HINTS[provider.id]}</span>
              </span>
              {provider.ready && <span className="rounded-full bg-success/15 px-2 py-0.5 text-2xs font-semibold text-success">{tr('settings.ready')}</span>}
            </button>
            {open === provider.id && <ProviderSettings provider={provider} onSpeech={put} onUnsavedChange={onUnsavedChange} />}
          </li>
        ))}
      </ul>
    </div>
  )
}

const ORDER: readonly SpeechProviderId[] = ['groq', 'minimax', 'local', 'openai', 'elevenlabs']

function ProviderSettings({ provider, onSpeech, onUnsavedChange }: {
  provider: SpeechProvider
  onSpeech: (speech: Speech) => void
  onUnsavedChange?: (unsaved: boolean) => void
}) {
  const client = useQueryClient()
  const speaking = useSpeaking()
  const [form, setForm] = useState({
    base_url: provider.base_url, stt_model: provider.stt_model, tts_model: provider.tts_model,
    voice: provider.voice, language: provider.language, speed: provider.speed,
  })
  const [key, setKey] = useState('')
  const dirty = key !== '' || (Object.keys(form) as (keyof typeof form)[]).some(name => form[name] !== provider[name])
  useEffect(() => {
    onUnsavedChange?.(dirty)
    return () => onUnsavedChange?.(false)
  }, [dirty, onUnsavedChange])
  const save = useMutation({
    mutationFn: async () => {
      let next = await saveSpeechProvider(provider.id, form)
      if (key !== '') next = await setSpeechKey(provider.id, key)
      return next
    },
    onSuccess: next => {
      if (key !== '' || form.base_url !== provider.base_url) {
        void client.resetQueries({ queryKey: audioModelsQuery({ provider: provider.id }).queryKey })
      }
      setKey('')
      onSpeech(next)
      const saved = next.providers.find(item => item.id === provider.id)
      if (saved) setForm({
        base_url: saved.base_url, stt_model: saved.stt_model, tts_model: saved.tts_model,
        voice: saved.voice, language: saved.language, speed: saved.speed,
      })
    },
  })
  const test = useMutation({ mutationFn: () => testSpeechProvider(provider.id) })
  const forget = useMutation({
    mutationFn: () => removeSpeechKey(provider.id),
    onSuccess: () => client.invalidateQueries({ queryKey: speechQuery.queryKey }),
  })
  const field = (name: 'stt_model' | 'tts_model' | 'voice', label: string) => (
    <label className="space-y-1.5 text-sm">
      <span className="font-medium">{label}</span>
      <Input dir="ltr" value={form[name]} onChange={event => setForm({ ...form, [name]: event.target.value })} />
    </label>
  )
  const sample = form.language === 'ar' ? 'مرحباً، أنا أيلول.' : 'Hello, this is how I sound.'
  const mine = `sample-${provider.id}`
  return (
    <form className="space-y-3 border-t border-border px-4 py-4" onSubmit={event => { event.preventDefault(); save.mutate() }}>
      {provider.id === 'local' && (
        <label className="block space-y-1.5 text-sm">
          <span className="font-medium">{tr('settings.address')}</span>
          <Input dir="ltr" value={form.base_url} onChange={event => setForm({ ...form, base_url: event.target.value })} />
        </label>
      )}
      {provider.needs_key && (
        <label className="block space-y-1.5 text-sm">
          <span className="font-medium">{tr('settings.apiKey')}</span>
          <Input type="password" autoComplete="off" dir="ltr" value={key} onChange={event => setKey(event.target.value)}
            placeholder={provider.key_set ? tr('settings.savedPasteANewOneToReplace') : tr('settings.pasteTheKey')} />
        </label>
      )}
      {provider.ready && key === '' && form.base_url === provider.base_url && (
        <AudioModels source={{ provider: provider.id }} selected={form} saved={provider}
          onPick={(field, id) => setForm(current => ({ ...current, [field]: id }))} />
      )}
      <div className="grid gap-3 sm:grid-cols-2">
        {(!provider.needs_key || provider.key_set) && <>
          {field('stt_model', tr('settings.listeningModel'))}
          {field('tts_model', tr('settings.speakingModel'))}
        </>}
        {field('voice', tr('settings.voice'))}
        <label className="space-y-1.5 text-sm">
          <span className="font-medium">{tr('settings.language')}</span>
          <select className={select} value={form.language}
            onChange={event => setForm({ ...form, language: event.target.value as typeof form.language })}>
            <option value="auto">{tr('settings.detectIt')}</option>
            <option value="ar">العربية</option>
            <option value="en">{tr('settings.english')}</option>
          </select>
        </label>
      </div>
      <label className="flex items-center gap-3 text-sm">
        <span className="font-medium">{tr('settings.speed')}</span>
        <input type="range" min={0.5} max={2} step={0.1} value={form.speed} className="flex-1 accent-[var(--accent-line)]"
          onChange={event => setForm({ ...form, speed: Number(event.target.value) })} />
        <span dir="ltr" className="w-9 text-end font-mono text-xs text-muted-foreground">{form.speed.toFixed(1)}×</span>
      </label>
      <div className="flex flex-wrap items-center gap-2">
        <Button type="submit" size="sm" disabled={save.isPending || (provider.needs_key && !provider.key_set && key === '')}>{tr('settings.save')}</Button>
        <Button type="button" size="sm" variant="outline" disabled={!provider.ready || dirty || test.isPending} onClick={() => test.mutate()}>{tr('settings.test')}</Button>
        <Button type="button" size="sm" variant="outline" disabled={!provider.ready || dirty}
          onClick={() => speaking.owner === mine ? stopSpeaking() : say(client, mine, [sample], provider)}>
          {speaking.owner === mine ? tr('settings.stop') : tr('settings.hearTheVoice')}
        </Button>
        {provider.key_set && <Button type="button" size="sm" variant="ghost" disabled={forget.isPending} onClick={() => forget.mutate()}>{tr('settings.removeKey')}</Button>}
      </div>
      {test.data !== undefined && <p role="status" className={test.data.ok ? 'text-sm text-success' : 'text-sm text-destructive-foreground'}>{test.data.message}</p>}
      {[save.error, test.error, forget.error].map((error, index) => error !== null && <ErrorLine key={index} error={error} />)}
      {speaking.error !== null && <p role="status" className="text-sm text-destructive-foreground">{speaking.error}</p>}
    </form>
  )
}
