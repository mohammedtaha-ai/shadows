// One job: what a person presses and reads while talking.
import { tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { AudioLines } from 'lucide-react'
import { speechQuery } from '@/api/speech'
import { useOpenSettings } from '@/app/navigation'
import { Button } from '@/components/ui/button'
import { LevelMeter } from './level-meter'
import type { TalkPhase } from './use-talk'

const SAYS: Record<TalkPhase, string> = {
  opening: tr('voice.openingTheMicrophone'),
  listening: tr('voice.listeningJustSpeak'),
  hearing: tr('voice.hearingYou'),
  writing: tr('voice.writingDownWhatYouSaid'),
  waiting: tr('voice.thinking'),
  speaking: tr('voice.speakingTalkOverItOrPressEsc'),
  failed: '',
}

export function TalkButton({ on, onStart, onStop }: { on: boolean; onStart: () => void; onStop: () => void }) {
  const speech = useQuery(speechQuery)
  const openSettings = useOpenSettings()
  const label = on ? tr('voice.endTheVoiceConversation') : tr('voice.talk')
  return (
    <Button type="button" size="icon" variant={on ? 'secondary' : 'ghost'} className="rounded-xl"
      aria-label={label} title={on ? label : tr('voice.talkSpeakAndHearTheAnswers')} aria-pressed={on}
      onClick={() => on ? onStop() : speech.data?.listen == null ? openSettings('voice') : onStart()}>
      <AudioLines aria-hidden />
    </Button>
  )
}

export function TalkStrip({ phase, level, problem, onInterrupt, onEnd }: {
  phase: TalkPhase
  level: number
  problem: string | null
  onInterrupt: () => void
  onEnd: () => void
}) {
  return (
    <section aria-label={tr('voice.voiceConversation')} className="flex flex-wrap items-center gap-3 rounded-2xl border border-accent-line/45 bg-accent/15 px-4 py-3 text-sm">
      <LevelMeter level={phase === 'failed' ? 0 : level} />
      <span className="min-w-48 flex-1">
        <span role="status" className="font-medium">{SAYS[phase]}</span>
        {problem !== null && <span role="status" className="block text-destructive-foreground">{problem}</span>}
      </span>
      {phase === 'speaking' && <Button type="button" size="sm" variant="outline" onClick={onInterrupt}>{tr('voice.stopSpeaking')}</Button>}
      <Button type="button" size="sm" variant="outline" onClick={onEnd}>{tr('voice.end')}</Button>
    </section>
  )
}
