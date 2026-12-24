// One job: a recording as words, through failures that pass by themselves.
import { ApiError } from '@/api/error'
import { transcribe } from '@/api/speech'
import { tryAgain } from './try-again'
import { VoiceError } from './voice-error'

const WAITS_MS = [500, 1500, 3000]
/** A provider can take minutes to give up: no new try starts this long after the first. */
const LAST_START_MS = 90_000

/** The words of `recording`. It stays in memory for the tries and goes with them. */
export async function writeDown(recording: Blob, signal: AbortSignal): Promise<string> {
  const began = Date.now()
  const answer = await tryAgain(
    () => transcribe(recording, signal).then(words => ({ words }), (error: unknown) => ({ error })),
    (last, tries) => {
      if ('words' in last || signal.aborted) return null
      const wait = waitAfter(last.error, tries)
      return wait === null || Date.now() + wait - began > LAST_START_MS ? null : wait
    },
    signal,
  )
  signal.throwIfAborted()
  if ('words' in answer) return answer.words.trim()
  throw answer.error instanceof ApiError ? answer.error : new VoiceError('notWrittenDown', { cause: answer.error })
}

/** Only a lost answer or trouble on the other side passes; a refused recording, or no
 * provider at all, would be refused again. */
function waitAfter(error: unknown, tries: number): number | null {
  if (!(error instanceof ApiError)) return null
  const { problem, retryAfterMs = 0 } = error
  const passing = problem.kind === 'unreachable' || problem.kind === 'timeout' || problem.status === 429 || problem.status >= 500
  const wait = WAITS_MS[tries - 1]
  return !passing || wait === undefined || retryAfterMs > Math.max(...WAITS_MS) ? null : Math.max(wait, retryAfterMs)
}
