// One job: the button that begins dictation or a talk, once the person knows where their voice goes.
import { AudioLines, Mic, Square } from 'lucide-react'
import { useRef, useState } from 'react'
import { Button } from '@/components/ui/button'
import { useLocale, useMessages } from '@/i18n'
import { chooseVoice, useVoiceChoices } from './choices'
import { voiceMessages } from './messages'
import { outsideNames, type VoicePlaces } from './sources'
import { VoiceCard } from './voice-card'

export type VoiceKind = 'dictation' | 'talk'

export function VoiceButton({ kind, places, on, busy = false, onStart, onStop }: {
  kind: VoiceKind
  places: VoicePlaces
  on: boolean
  /** The microphone is opening or the words are on their way: a press waits, and the keyboard stays here. */
  busy?: boolean
  onStart: () => void
  onStop: () => void
}) {
  const t = useMessages(voiceMessages)
  const { locale } = useLocale()
  const { agreed } = useVoiceChoices()
  const button = useRef<HTMLButtonElement | null>(null)
  const [asking, setAsking] = useState(false)
  const talk = kind === 'talk'
  const place = talk ? places.talk : places.dictation
  const outside = place === null ? [] : outsideNames(place)
  const missing = outside.filter(({ key }) => !agreed.includes(key))
  const names = [...new Set(outside.map(({ name }) => name))]
  const name = names.length === 0 ? null : new Intl.ListFormat(locale).format(names)
  const reading = places.state === 'reading'
  const label = on ? t(talk ? 'endTheVoiceConversation' : 'stopRecording')
    : place === null ? t(talk ? 'talk' : 'dictate')
    : name === null ? t(talk ? 'talkHere' : 'dictateHere')
    : t(talk ? 'talkThrough' : 'dictateThrough', { name })
  const needsCard = !on && (place === null || missing.length > 0)
  const press = () => {
    if (on) onStop()
    else if (needsCard) setAsking(now => !now)
    else onStart()
  }
  return (
    <>
      <Button ref={button} type="button" variant={!on ? 'ghost' : talk ? 'secondary' : 'destructive'} className="gap-1.5 rounded-xl px-2 aria-disabled:opacity-50"
        aria-label={label} title={reading ? t('checkingWhereItGoes') : label} aria-pressed={on}
        aria-haspopup={needsCard ? 'dialog' : undefined} aria-expanded={needsCard ? asking : undefined}
        disabled={busy || (reading && !on)} focusableWhenDisabled onClick={press}>
        {talk ? <AudioLines aria-hidden /> : on ? <Square aria-hidden className="fill-current" /> : <Mic aria-hidden />}
        {place !== null && !on && <span className="max-w-24 truncate text-xs font-normal text-muted-foreground">{name ?? t('thisDevice')}</span>}
      </Button>
      <VoiceCard kind={kind} places={places} open={asking && needsCard} anchor={button} onClose={() => setAsking(false)}
        onAgree={() => {
          setAsking(false)
          chooseVoice({ agreed: [...agreed, ...missing.map(({ key }) => key)] })
          onStart()
        }} />
    </>
  )
}
