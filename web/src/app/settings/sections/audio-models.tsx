// Model discovery is separate from opening a call or generating paid audio.
import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'
import { audioModelsQuery, type AudioModel, type LiveKey, type ModelSource } from '@/api/speech'
import { Button } from '@/components/ui/button'
import { formatNumber, tr, type TextKey } from '@/i18n'

const kinds: Record<AudioModel['kind'], TextKey> = {
  live: 'settings.audioLive', transcription: 'settings.audioStt',
  synthesis: 'settings.audioTts', audio: 'settings.audioOther',
}

const usd = (value: number) => formatNumber(value, {
  style: 'currency', currency: 'USD', minimumFractionDigits: 0, maximumFractionDigits: 6,
})

function price(rate: AudioModel['rate']) {
  if (!rate) return tr('settings.audioUnknown')
  switch (rate.unit) {
    case 'minute': return tr('settings.audioMinute', { usd: usd(rate.usd) })
    case 'hour': return tr('settings.audioHour', { usd: usd(rate.usd) })
    case 'million_characters': return tr('settings.audioChars', { usd: usd(rate.usd) })
    case 'million_audio_tokens': return tr('settings.audioTokens', { input: usd(rate.input), output: usd(rate.output) })
    case 'million_tts_tokens': return tr('settings.audioTtsTokens', { text: usd(rate.text), audio: usd(rate.audio) })
  }
}

export function LiveModels({ keys }: { keys: LiveKey[] }) {
  const [picked, pick] = useState('')
  const current = keys.find(k => k.id === picked) ?? keys.find(k => k.state === 'works') ?? keys[0]
  if (!current) return null
  return <div className="space-y-2">
    {keys.length > 1 && <label className="flex items-center gap-3 text-xs">
      <span>{tr('settings.audioKey')}</span>
      <select className="h-8 min-w-0 max-w-60 rounded-lg border border-input bg-input-background px-2"
        value={current.id} onChange={e => pick(e.target.value)}>
        {keys.map(k => <option key={k.id} value={k.id}>{k.name}</option>)}
      </select>
    </label>}
    <AudioModels source={{ keyId: current.id }} />
  </div>
}

type Choice = { stt_model: string; tts_model: string }

export function AudioModels({ source, selected, saved, onPick }: {
  source: ModelSource
  selected?: Choice
  /** What the server holds: a choice that differs is not in use yet. */
  saved?: Choice
  onPick?: (field: keyof Choice, id: string) => void
}) {
  const { data, isFetching, isError, refetch } = useQuery(audioModelsQuery(source))
  const local = 'provider' in source && source.provider === 'local'
  return <section aria-label={tr('settings.audioModels')} className="rounded-xl border border-border bg-card p-3 text-xs">
    <div className="flex flex-wrap items-center justify-between gap-1">
      <h4 className="font-medium text-sm">{tr('settings.audioModels')}</h4>
      <Button size="sm" variant="ghost" type="button" disabled={isFetching}
        onClick={() => void refetch()}>{tr('settings.audioRefresh')}</Button>
    </div>
    {isFetching && <p role="status">{tr('settings.audioLoading')}</p>}
    {isError && <p role="alert" className="text-destructive-foreground">{tr('settings.audioFailed')}</p>}
    {data && !isError && <>
      {data.call_model && <p className="my-1 text-muted-foreground">
        {tr('settings.audioCallModel')} <bdi dir="ltr" className="font-mono">{data.call_model}</bdi>
      </p>}
      {data.models.length === 0 ? <p>{tr('settings.audioEmpty')}</p> :
        <ul className="max-h-60 divide-y divide-border overflow-y-auto">
          {data.models.map(model => {
            const field = model.kind === 'transcription' ? 'stt_model' : model.kind === 'synthesis' ? 'tts_model' : null
            const active = field && selected?.[field] === model.id
            return <li key={model.id} className="flex flex-wrap items-center gap-x-3 gap-y-1 py-2">
              <div className="min-w-0 flex-1 basis-44 space-y-1">
                <bdi dir="ltr" className="font-mono wrap-anywhere">{model.id}</bdi>
                <div className="flex flex-wrap gap-x-2 text-muted-foreground">
                  <span>{tr(kinds[model.kind])}</span>
                  {model.reference && <span>{tr('settings.audioReference')}</span>}
                  {data.call_model === model.id && <span className="text-success">{tr('settings.audioCurrent')}</span>}
                </div>
              </div>
              {!local && <span className="text-muted-foreground tabular-nums">{price(model.rate)}</span>}
              {onPick && field && model.selectable && <Button type="button" size="sm" variant="outline"
                disabled={Boolean(active)} onClick={() => onPick(field, model.id)}>
                {tr(!active ? 'settings.audioSelect' : saved?.[field] === model.id ? 'settings.audioSelected' : 'settings.audioUnsaved')}
              </Button>}
            </li>
          })}
        </ul>}
      <p className="mt-2 text-muted-foreground">
        {tr(local ? 'settings.audioLocal' : 'settings.audioPrices')}{' '}
        {data.pricing_url && <a className="underline" href={data.pricing_url} target="_blank" rel="noreferrer">
          {tr('settings.audioRatesLink')}
        </a>}
      </p>
    </>}
  </section>
}
