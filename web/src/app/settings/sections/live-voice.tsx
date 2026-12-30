// One job: the live call's keys and voice.
import { shipped, tr } from '@/i18n'
import { useMutation } from '@tanstack/react-query'
import { chooseLiveVoice, type LiveVoice, type Speech } from '@/api/speech'
import { ErrorLine } from '../../error-line'
import { LiveKeys } from './live-keys'
import { LiveModels } from './audio-models'

export function LiveVoiceSettings({ live, select, onSpeech, onUnsavedChange }: {
  live: LiveVoice
  /** How this section's menus look. */
  select: string
  onSpeech: (speech: Speech) => void
  onUnsavedChange?: (unsaved: boolean) => void
}) {
  const choose = useMutation({ mutationFn: chooseLiveVoice, onSuccess: onSpeech })
  // A key at its limit or refused opens no call, however many are saved.
  const ready = live.key_set && live.keys.some(key => key.state === 'works' || key.state === 'untried')
  return (
    <section aria-label={tr('settings.liveCall')} className="space-y-3 rounded-xl border border-accent-line/35 bg-accent/10 p-4">
      <div className="flex items-start gap-3">
        <div className="min-w-0 flex-1 space-y-1">
          <h3 className="text-sm font-semibold">{tr('settings.liveCall')}</h3>
          <p className="text-xs text-muted-foreground">
            {tr('settings.talkWithThePlannerTheDesignerOr', { live: live.label })}
          </p>
        </div>
        {ready && <span className="rounded-full bg-success/15 px-2 py-0.5 text-2xs font-semibold text-success">{tr('settings.ready')}</span>}
      </div>
      <LiveKeys live={live} onSpeech={onSpeech} onUnsavedChange={onUnsavedChange} />
      {live.key_set && live.keys.length > 0 && <LiveModels keys={live.keys} />}
      <p className="text-xs text-muted-foreground">{tr('settings.theFirstKeyIsTriedFirst')}</p>
      <label className="block space-y-1.5 text-sm">
        <span className="block font-medium">{tr('settings.voice')}</span>
        <select className={select} value={live.voice} disabled={choose.isPending} onChange={event => choose.mutate(event.target.value)}>
          {live.voices.map(voice => <option key={voice.id} value={voice.id}>{voice.id}: {shipped(`live-voice-${voice.id}`, voice.description)}</option>)}
        </select>
      </label>
      {choose.error !== null && <ErrorLine error={choose.error} />}
      <p className="text-xs text-muted-foreground">
        {tr('settings.livePrivacy')}
      </p>
    </section>
  )
}
