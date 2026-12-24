import { useMessages } from '@/i18n'
import { voiceMessages } from './messages'
// One job: what a person presses and reads while talking.
import { useQuery } from '@tanstack/react-query'
import { AudioLines } from 'lucide-react'
import { speechQuery } from '@/api/speech'
import { useOpenSettings } from '@/app/navigation'
import { Button } from '@/components/ui/button'
import { LevelMeter } from './level-meter'
import { ProblemText } from './problem-text'
import type { TalkPhase } from './use-talk'

const SAYS: Record<TalkPhase, keyof typeof voiceMessages.en | ''> = {
  opening: 'openingTheMicrophone',
  listening: 'listeningJustSpeak',
  hearing: 'hearingYou',
  writing: 'writingDownWhatYouSaid',
  sending: 'sendingWhatYouSaid',
  waiting: 'thinking',
  speaking: 'speakingTalkOverItOrPress',
  failed: '',
}

export function TalkButton({ on, onStart, onStop }: { on: boolean; onStart: () => void; onStop: () => void }) {
  const t = useMessages(voiceMessages)
  const speech = useQuery(speechQuery)
  const openSettings = useOpenSettings()
  const label = on ? t('endTheVoiceConversation') : t('talk')
  return (
    <Button type="button" size="icon" variant={on ? 'secondary' : 'ghost'} className="rounded-xl"
      aria-label={label} title={on ? label : t('talkSpeakAndHearTheAnswers')} aria-pressed={on}
      onClick={() => on ? onStop() : speech.data?.listen == null ? openSettings('voice') : onStart()}>
      <AudioLines aria-hidden />
    </Button>
  )
}

export function TalkStrip({ phase, level, problem, onInterrupt, onEnd }: {
  phase: TalkPhase
  level: number
  problem: Error | null
  onInterrupt: () => void
  onEnd: () => void
}) {
  const t = useMessages(voiceMessages)
  return (
    <section aria-label={t('voiceConversation')} className="flex flex-wrap items-center gap-3 rounded-2xl border border-accent-line/45 bg-accent/15 px-4 py-3 text-sm">
      <LevelMeter level={phase === 'failed' ? 0 : level} />
      <div className="min-w-48 flex-1">
        <span role="status" className="font-medium">{SAYS[phase] && t(SAYS[phase])}</span>
        {problem !== null && <div role="status" className="text-destructive-foreground"><ProblemText problem={problem} /></div>}
      </div>
      {phase === 'speaking' && <Button type="button" size="sm" variant="outline" onClick={onInterrupt}>{t('stopSpeaking')}</Button>}
      <Button type="button" size="sm" variant="outline" onClick={onEnd}>{t('end')}</Button>
    </section>
  )
}
