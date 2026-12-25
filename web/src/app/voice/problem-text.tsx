// One job: why the voice stopped, in the reader's language.
import { ApiError } from '@/api/error'
import { useCoreWords } from '@/app/core-words'
import { ErrorLine } from '@/app/error-line'
import { SystemWords } from '@/app/system-words'
import { useMessages } from '@/i18n'
import { voiceMessages } from './messages'
import { VoiceError } from './voice-error'

export function ProblemText({ problem }: { problem: Error }) {
  const t = useMessages(voiceMessages)
  const core = useCoreWords()
  if (problem instanceof VoiceError) return <>{t(problem.code)}</>
  // Core says what the provider did in a sentence written for the person: that is the cause.
  if (problem instanceof ApiError && problem.problem.kind === 'daemon' && problem.problem.code === 'SPEECH_PROVIDER_FAILED') {
    const cause = core.speech(problem.message)
    if (cause !== null) return <><p dir="auto">{cause}</p>{cause !== problem.message && <SystemWords message={problem.message} />}</>
  }
  return <ErrorLine error={problem} />
}
