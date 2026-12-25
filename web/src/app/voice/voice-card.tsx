// One job: what a person is told before their voice first goes somewhere, or why it cannot go anywhere yet.
import { useQueryClient } from '@tanstack/react-query'
import { type ReactNode, type RefObject, useEffect, useRef } from 'react'
import { speechQuery } from '@/api/speech'
import { ErrorLine } from '@/app/error-line'
import { useOpenSettings } from '@/app/navigation'
import { Button } from '@/components/ui/button'
import { Popover, PopoverContent } from '@/components/ui/popover'
import { useLocale, useMessages } from '@/i18n'
import { pauseInWords, useVoiceChoices } from './choices'
import { voiceMessages } from './messages'
import { outside } from './provider-source'
import type { TalkPlaces, VoicePlaces } from './sources'
import type { VoiceKind } from './voice-button'

export function VoiceCard({ kind, places, open, anchor, onClose, onAgree }: {
  kind: VoiceKind
  places: VoicePlaces
  open: boolean
  anchor: RefObject<HTMLButtonElement | null>
  onClose: () => void
  onAgree: () => void
}) {
  const t = useMessages(voiceMessages)
  const client = useQueryClient()
  const openSettings = useOpenSettings()
  const settings = (label: string, first: boolean) => (
    <Button type="button" size="sm" variant={first ? 'default' : 'outline'} onClick={() => {
      onClose()
      void client.invalidateQueries({ queryKey: speechQuery.queryKey })
      openSettings('voice')
    }}>{label}</Button>
  )
  const { talk, dictation } = places
  /** The talk's own strip takes the keyboard; the button would end the talk at the next key press. */
  const talks = useRef(false)
  useEffect(() => { if (open) talks.current = false }, [open])
  return (
    <Popover open={open} onOpenChange={(next, { event }) => {
      // The button's own press opens and closes the card.
      if (!next && !(event.target instanceof Node && anchor.current?.contains(event.target) && event.type !== 'keydown')) onClose()
    }}>
      <PopoverContent side="top" align="end" anchor={anchor} finalFocus={() => talks.current ? false : anchor.current} className="w-80 max-w-[calc(100vw-1rem)] space-y-3">
        {places.state === 'unread' ? <>
          <Lines title={t('whereUnread')} />
          {places.error !== null && <ErrorLine error={places.error} onRetry={places.again} />}
        </> : kind === 'talk' && talk !== null ? <>
          <TalkCard places={talk} />
          <Row><Button type="button" size="sm" onClick={() => { talks.current = true; onAgree() }}>{t('startTalking')}</Button>{settings(t('voiceSettings'), false)}</Row>
        </> : kind === 'dictation' && dictation?.outside != null ? <>
          <Lines title={t('voiceGoesTo', { name: dictation.outside })}>
            <p>{t('writtenBy', { name: dictation.outside })} {t('dictationAgreed')}</p>
            <p>{t('notKeptHere', { name: dictation.outside })}</p>
          </Lines>
          <Row><Button type="button" size="sm" onClick={onAgree}>{t('startDictating')}</Button>{settings(t('voiceSettings'), false)}</Row>
        </> : <>
          <Lines title={t(kind === 'talk' && dictation !== null ? 'talkNeedsProvider' : 'noSpeechProviderYet')}>
            <p>{t('twoEasyWaysPasteAGroq')} <code dir="ltr" className="font-mono text-xs">uv run scripts/local-voice.py</code></p>
          </Lines>
          <Row>{settings(t('setUpVoice'), true)}</Row>
        </>}
      </PopoverContent>
    </Popover>
  )
}

function TalkCard({ places: { hears, reads } }: { places: TalkPlaces }) {
  const t = useMessages(voiceMessages)
  const { locale } = useLocale()
  const { pause } = useVoiceChoices()
  const listener = outside(hears)
  const reader = reads === null ? null : outside(reads)
  return (
    <Lines title={listener === null ? t('talkHere') : t('voiceGoesTo', { name: listener })}>
      <p>{listener === null ? t('writtenHere') : t('writtenBy', { name: listener })} {reader === null ? t('readHere') : t('readBy', { name: reader })}</p>
      <p>{pause === 0 ? t('sendsWhenPressed') : t('sendsAfter', { time: pauseInWords(pause, locale) })}</p>
      {listener !== null && <p>{t('notKeptHere', { name: listener })}</p>}
    </Lines>
  )
}

function Lines({ title, children }: { title: string; children?: ReactNode }) {
  return (
    <div className="space-y-2">
      <p className="font-medium">{title}</p>
      <div className="space-y-2 text-muted-foreground empty:hidden">{children}</div>
    </div>
  )
}

const Row = ({ children }: { children: ReactNode }) => <div className="flex flex-wrap gap-2">{children}</div>
