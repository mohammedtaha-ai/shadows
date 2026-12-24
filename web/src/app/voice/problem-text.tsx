// One job: why the voice stopped, in the reader's language.
import { ErrorLine } from '@/app/error-line'
import { useMessages } from '@/i18n'
import { voiceMessages } from './messages'
import { VoiceError } from './voice-error'

export function ProblemText({ problem }: { problem: Error }) {
  const t = useMessages(voiceMessages)
  return problem instanceof VoiceError ? <>{t(problem.code)}</> : <ErrorLine error={problem} />
}
