import { useMessages } from '@/i18n'
import { voiceMessages } from './messages'
// One job: what a person presses and reads while dictating.
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { Mic, Square, X } from 'lucide-react'
import { useState } from 'react'
import { speechQuery } from '@/api/speech'
import { useOpenSettings } from '@/app/navigation'
import { Button } from '@/components/ui/button'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { LevelMeter } from './level-meter'
import { ProblemText } from './problem-text'

export type Phase = 'idle' | 'opening' | 'recording' | 'writing'

export function DictationStrip({ phase, level, problem, onSend, onClose }: {
  phase: Phase
  level: number
  problem: Error | null
  /** Absent where words are only ever written into the box. */
  onSend: (() => void) | null
  onClose: () => void
}) {
  const t = useMessages(voiceMessages)
  return (
    <div className="flex flex-wrap items-center gap-3 rounded-xl border border-accent-line/35 bg-accent/10 px-3 py-2 text-sm">
      {phase === 'recording' && <LevelMeter level={level} />}
      <div role="status" className="min-w-48 flex-1">
        {phase === 'opening' && t('openingTheMicrophone')}
        {phase === 'recording' && t('listeningPressTheSquareToStop')}
        {phase === 'writing' && t('writingDownWhatYouSaid')}
        {phase === 'idle' && problem !== null && <ProblemText problem={problem} />}
      </div>
      {phase === 'recording' && onSend !== null && <Button type="button" size="sm" onClick={onSend}>{t('stopAndSend')}</Button>}
      <Button type="button" size="icon-sm" variant="ghost" aria-label={phase === 'idle' ? t('dismiss') : t('cancel')} onClick={onClose}>
        <X aria-hidden />
      </Button>
    </div>
  )
}

export function MicButton({ phase, onStart, onStop }: {
  phase: Phase
  onStart: () => void
  onStop: () => void
}) {
  const t = useMessages(voiceMessages)
  const client = useQueryClient()
  const speech = useQuery(speechQuery)
  const openSettings = useOpenSettings()
  const [explaining, setExplaining] = useState(false)
  const recording = phase === 'recording'
  if (speech.data !== undefined && speech.data.listen == null) {
    return (
      <Popover open={explaining} onOpenChange={setExplaining}>
        <PopoverTrigger render={<Button type="button" size="icon" variant="ghost" aria-label={t('speakYourMessage')} className="rounded-xl" />}>
          <Mic aria-hidden />
        </PopoverTrigger>
        <PopoverContent side="top" align="end" className="space-y-2">
          <p className="font-medium">{t('noSpeechProviderYet')}</p>
          <p className="text-muted-foreground">{t('twoEasyWaysPasteAGroq')} <code dir="ltr" className="font-mono text-xs">uv run scripts/local-voice.py</code></p>
          <Button type="button" size="sm" onClick={() => { setExplaining(false); void client.invalidateQueries({ queryKey: speechQuery.queryKey }); openSettings('voice') }}>{t('setUpVoice')}</Button>
        </PopoverContent>
      </Popover>
    )
  }
  return (
    <Button type="button" size="icon" variant={recording ? 'destructive' : 'ghost'} className="rounded-xl"
      aria-label={recording ? t('stopRecording') : t('speakYourMessage')} aria-pressed={recording}
      title={recording ? t('stopRecording') : t('speakYourMessage')}
      disabled={phase === 'opening' || phase === 'writing'}
      onClick={recording ? onStop : onStart}>
      {recording ? <Square aria-hidden className="fill-current" /> : <Mic aria-hidden />}
    </Button>
  )
}
