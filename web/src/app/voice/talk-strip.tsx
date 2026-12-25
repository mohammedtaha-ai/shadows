// One job: what a person reads and presses while talking.
import { useEffect, useRef } from 'react'
import { returnFocus } from '@/app/focus-return'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { LevelMeter } from './level-meter'
import { voiceMessages } from './messages'
import { ProblemText } from './problem-text'
import { outside } from './provider-source'
import type { Talk, TalkPhase } from './use-talk'

type Says = keyof typeof voiceMessages.en

const SAYS: Record<TalkPhase, Says | null> = {
  opening: 'openingTheMicrophone',
  listening: 'listeningJustSpeak',
  hearing: 'hearingYou',
  writing: 'writingDownWhatYouSaid',
  sending: 'sendingWhatYouSaid',
  waiting: 'thinking',
  speaking: 'speakingTalkOverItOrPress',
  stuck: null,
  failed: null,
}

function says({ phase, quiet, held, behind, asks }: Talk): Says | null {
  if (phase === 'hearing' && held) return 'held'
  if (phase === 'hearing' && quiet !== null) return quiet.left === null ? 'waitsForPress' : 'paused'
  if (phase === 'waiting' && asks) return 'asksYou'
  if (phase === 'waiting' && behind) return 'waitsBehind'
  return SAYS[phase]
}

export function TalkStrip({ talk, onStopAgent, stopping }: {
  talk: Talk
  /** Ends the turn that runs. The button pressed for it goes with the turn, so `next` gets the keyboard. */
  onStopAgent: (next: HTMLElement) => void
  stopping: boolean
}) {
  const t = useMessages(voiceMessages)
  const main = useRef<HTMLButtonElement | null>(null)
  // The Talk button would end the talk at the next key press; this one sends what is said.
  useEffect(() => {
    main.current?.focus()
    return () => returnFocus(null)
  }, [])
  const { phase, quiet, problem, places } = talk
  const line = says(talk)
  const closed = phase === 'failed'
  const speaking = phase === 'speaking'
  const hears = places.talk === null ? null : outside(places.talk.hears)
  // One button for the one thing to do now, so the keyboard stays on it from the first word to the reply.
  // `aria-disabled` alone, here and beside it: a `disabled` button of the kit swallows Escape, which ends the talk.
  const action = closed ? { label: t('startTalking'), act: talk.start, able: true }
    : phase === 'stuck' ? { label: t('tryAgain'), act: talk.again, able: true }
    : speaking ? { label: t('stopTheVoice'), act: talk.interrupt, able: true }
    : { label: t('sendNow'), act: talk.sendNow, able: phase === 'hearing' }
  return (
    <section aria-label={t('voiceConversation')} className="relative space-y-2 overflow-hidden rounded-2xl border border-accent-line/45 bg-accent/15 px-4 py-3 text-sm">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
        <LevelMeter level={closed || phase === 'stuck' ? 0 : talk.level} />
        <div className="min-w-48 flex-1">
          <p role="status" className="font-medium empty:hidden">{line !== null && t(line)}</p>
          {problem !== null && <div role="status" className="text-destructive-foreground">
            <ProblemText problem={problem} />{phase === 'stuck' && <p>{t('soundKept')}</p>}
          </div>}
          {!closed && <p className="text-xs text-muted-foreground">{hears === null ? t('writtenHere') : t('voiceGoesTo', { name: hears })}</p>}
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {phase === 'stuck' ? <Button type="button" size="sm" variant="outline" onClick={talk.skip}>{t('leaveIt')}</Button>
            : !closed && !speaking && !talk.byPress && <Button type="button" size="sm" variant="outline" aria-pressed={talk.held}
              aria-disabled={phase !== 'hearing'} className="aria-disabled:opacity-50 aria-pressed:bg-foreground/12" onClick={talk.hold}>{t('hold')}</Button>}
          <Button ref={main} type="button" size="sm" className="aria-disabled:opacity-50" aria-disabled={!action.able} onClick={action.act}>{action.label}</Button>
          <Button type="button" size="sm" variant="ghost" onClick={talk.stop}>{t('end')}</Button>
        </div>
      </div>
      {(talk.silenced || talk.behind) && (
        <div className="flex flex-wrap items-center gap-x-3 gap-y-2 border-t border-accent-line/25 pt-2">
          <p role="status" className="min-w-48 flex-1">{talk.silenced ? t('voiceStopped') : t('agentStillWorks')}</p>
          <Button type="button" size="sm" variant="outline" aria-disabled={stopping} className="aria-disabled:opacity-50"
            onClick={event => { if (!stopping) onStopAgent(main.current ?? event.currentTarget) }}>{stopping ? t('stoppingTheAgent') : t('stopTheAgent')}</Button>
        </div>
      )}
      {/* The pause running out, as long as it truly has left; the line above says it in words. */}
      {quiet?.left != null && <span aria-hidden data-pause-left className="absolute start-0 bottom-0 h-1 bg-accent-line" style={{ inlineSize: `${quiet.left * 100}%` }} />}
    </section>
  )
}
