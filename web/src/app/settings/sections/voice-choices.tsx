// One job: what the person chose about their voice in this browser: who writes dictation down, how long a pause lasts, whether replies are read.
import { useId } from 'react'
import { chooseVoice, PAUSES, pauseInWords, stopSpeaking, useHasDeviceVoice, useVoiceChoices, useVoicePlaces } from '@/app/voice'
import { useLocale, useMessages } from '@/i18n'
import { settingsMessages } from './voice-messages'

const select = 'h-8 w-full rounded-lg border border-input bg-input-background px-2 text-sm text-foreground outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50'

export function VoiceChoices() {
  const t = useMessages(settingsMessages)
  const { locale } = useLocale()
  const { pause, dictateHere, readReplies } = useVoiceChoices()
  const { either } = useVoicePlaces()
  const canRead = useHasDeviceVoice()
  const ids = useId()
  return (
    <section aria-labelledby={`${ids}-title`} className="space-y-4">
      <h3 id={`${ids}-title`} className="text-sm font-medium">{t('inThisBrowser')}</h3>
      {either !== null && (
        <label className="block space-y-1.5 text-sm">
          <span className="font-medium">{t('dictationWrittenBy')}</span>
          <select className={select} value={dictateHere ? 'here' : 'provider'} onChange={event => chooseVoice({ dictateHere: event.target.value === 'here' })}>
            <option value="here">{t('thisDeviceNothingLeaves')}</option>
            <option value="provider">{either.id === 'local' ? t('localServer') : either.label}</option>
          </select>
        </label>
      )}
      <div className="space-y-1.5 text-sm">
        <label htmlFor={`${ids}-pause`} className="block font-medium">{t('pauseInATalk')}</label>
        <select id={`${ids}-pause`} aria-describedby={`${ids}-pause-about`} className={select} value={pause} onChange={event => chooseVoice({ pause: Number(event.target.value) })}>
          {PAUSES.map(seconds => <option key={seconds} value={seconds}>{seconds === 0 ? t('onlyByPress') : t('timeOfQuiet', { time: pauseInWords(seconds, locale) })}</option>)}
        </select>
        <p id={`${ids}-pause-about`} className="text-xs text-muted-foreground">{t('pauseAbout')}</p>
      </div>
      <div className="space-y-1.5 text-sm">
        <label className="flex items-center justify-between gap-3">
          <span className="font-medium">{t('readReplies')}</span>
          <input type="checkbox" role="switch" aria-describedby={`${ids}-read-about`} checked={canRead && readReplies} disabled={!canRead}
            onChange={event => {
              if (!event.target.checked) stopSpeaking()
              chooseVoice({ readReplies: event.target.checked })
            }} />
        </label>
        <p id={`${ids}-read-about`} className="text-xs text-muted-foreground">{t(canRead ? 'readRepliesAbout' : 'noDeviceVoice')}</p>
      </div>
    </section>
  )
}
