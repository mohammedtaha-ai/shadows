// One job: what a person reads and presses while dictating.
import { X } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { LevelMeter } from './level-meter'
import { voiceMessages } from './messages'
import { ProblemText } from './problem-text'
import type { Source } from './take'

export type Phase = 'idle' | 'opening' | 'recording' | 'writing'

export function DictationStrip({ phase, level, source, problem, onSend, onAgain, onClose }: {
  phase: Phase
  level: number
  source: Source
  problem: Error | null
  /** Absent where words are only ever written into the box. */
  onSend: (() => void) | null
  /** Asks for the words of the sound still held; absent when none is. */
  onAgain: (() => void) | null
  onClose: () => void
}) {
  const t = useMessages(voiceMessages)
  return (
    <div className="flex items-start gap-2 rounded-xl border border-accent-line/35 bg-accent/10 px-3 py-2 text-sm">
      <div className="flex min-w-0 flex-1 flex-wrap items-center gap-x-3 gap-y-2">
        {phase === 'recording' && source.keepsSound && <LevelMeter level={level} />}
        <div className="min-w-48 flex-1">
          <div role="status">
            {phase === 'opening' && t('openingTheMicrophone')}
            {phase === 'recording' && t('listeningPressTheSquareToStop')}
            {phase === 'writing' && t('writingDownWhatYouSaid')}
            {phase === 'idle' && problem !== null && <><ProblemText problem={problem} />{onAgain !== null && <p>{t('soundKept')}</p>}</>}
          </div>
          {phase !== 'idle' && <p className="text-xs text-muted-foreground">
            {source.outside === null ? t('writtenHere') : t('voiceGoesTo', { name: source.outside })}
          </p>}
        </div>
        {phase === 'recording' && onSend !== null && <Button type="button" size="sm" onClick={onSend}>{t('stopAndSend')}</Button>}
        {phase === 'idle' && onAgain !== null && <Button type="button" size="sm" onClick={onAgain}>{t('tryAgain')}</Button>}
      </div>
      <Button type="button" size="icon-sm" variant="ghost" aria-label={phase === 'idle' ? t('dismiss') : t('cancel')} onClick={onClose}>
        <X aria-hidden />
      </Button>
    </div>
  )
}
