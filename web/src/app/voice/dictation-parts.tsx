// One job: what a person presses and reads while dictating.
import { Rich, tr } from '@/i18n'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { Mic, Square, X } from 'lucide-react'
import { useState } from 'react'
import { speechQuery } from '@/api/speech'
import { useOpenSettings } from '@/app/navigation'
import { Button } from '@/components/ui/button'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { LevelMeter } from './level-meter'

export type Phase = 'idle' | 'opening' | 'recording' | 'writing'

export function DictationStrip({ phase, level, problem, onSend, onClose }: {
  phase: Phase
  level: number
  problem: string | null
  /** Absent where words are only ever written into the box. */
  onSend: (() => void) | null
  onClose: () => void
}) {
  return (
    <div className="flex flex-wrap items-center gap-3 rounded-xl border border-accent-line/35 bg-accent/10 px-3 py-2 text-sm">
      {phase === 'recording' && <LevelMeter level={level} />}
      <span role="status" className="min-w-48 flex-1">
        {phase === 'opening' && tr('voice.openingTheMicrophone')}
        {phase === 'recording' && tr('voice.listeningPressTheSquareToStopEsc')}
        {phase === 'writing' && tr('voice.writingDownWhatYouSaid')}
        {phase === 'idle' && problem}
      </span>
      {phase === 'recording' && onSend !== null && <Button type="button" size="sm" onClick={onSend}>{tr('voice.stopAndSend')}</Button>}
      <Button type="button" size="icon-sm" variant="ghost" aria-label={phase === 'idle' ? tr('voice.dismiss') : tr('voice.cancel')} onClick={onClose}>
        <X aria-hidden />
      </Button>
    </div>
  )
}

export function MicButton({ phase, label = tr('voice.speakYourMessage'), onStart, onStop }: {
  phase: Phase
  label?: string
  onStart: () => void
  onStop: () => void
}) {
  const client = useQueryClient()
  const speech = useQuery(speechQuery)
  const openSettings = useOpenSettings()
  const [explaining, setExplaining] = useState(false)
  const recording = phase === 'recording'
  if (speech.data !== undefined && speech.data.listen == null) {
    return (
      <Popover open={explaining} onOpenChange={setExplaining}>
        <PopoverTrigger render={<Button type="button" size="icon" variant="ghost" aria-label={label} className="rounded-xl" />}>
          <Mic aria-hidden />
        </PopoverTrigger>
        <PopoverContent side="top" align="end" className="space-y-2">
          <p className="font-medium">{tr('voice.noSpeechProviderYet')}</p>
          <p className="text-muted-foreground"><Rich text="voice.twoEasyWaysPasteAGroqKey" parts={{ code: <code dir="ltr" className="font-mono text-xs" /> }} /></p>
          <Button type="button" size="sm" onClick={() => { setExplaining(false); void client.invalidateQueries({ queryKey: speechQuery.queryKey }); openSettings('voice') }}>{tr('voice.setUpVoice')}</Button>
        </PopoverContent>
      </Popover>
    )
  }
  return (
    <Button type="button" size="icon" variant={recording ? 'destructive' : 'ghost'} className="rounded-xl"
      aria-label={recording ? tr('voice.stopRecording') : label} aria-pressed={recording}
      title={recording ? tr('voice.stopRecording') : label}
      disabled={phase === 'opening' || phase === 'writing'}
      onClick={recording ? onStop : onStart}>
      {recording ? <Square aria-hidden className="fill-current" /> : <Mic aria-hidden />}
    </Button>
  )
}
