import { useMessages } from '@/i18n'
import { voiceMessages } from './messages'
// One job: the button that reads one reply aloud, and stops it.
import { useQueryClient } from '@tanstack/react-query'
import { Square, Volume2 } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { sentences, spoken } from './clean-text'
import { ProblemText } from './problem-text'
import { say, stopSpeaking, useSpeaking } from './speaker'

export function ReadAloud({ id, text }: { id: string; text: string }) {
  const t = useMessages(voiceMessages)
  const client = useQueryClient()
  const speaking = useSpeaking()
  const mine = speaking.owner === id
  const label = mine ? t('stopReading') : t('readAloud')
  return (
    <>
      <Button type="button" variant="ghost" size="icon-xs" aria-label={label} title={label} aria-pressed={mine}
        onClick={() => mine ? stopSpeaking() : say(client, id, sentences(spoken(text), 0, true).parts)}>
        {mine ? <Square aria-hidden className="fill-current" /> : <Volume2 aria-hidden />}
      </Button>
      {speaking.failed === id && speaking.problem !== null &&
        <div role="status" className="text-xs text-destructive-foreground"><ProblemText problem={speaking.problem} /></div>}
    </>
  )
}
