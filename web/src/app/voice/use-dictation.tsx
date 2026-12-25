// One job: speaking into a message box, from the press to the words, whoever writes them down.
import { type RefObject, useCallback, useEffect, useRef, useState } from 'react'
import { ApiError } from '@/api/error'
import { returnFocus } from '@/app/focus-return'
import { DictationStrip, type Phase } from './dictation-strip'
import { useVoicePlaces } from './sources'
import { stopSpeaking } from './speaker'
import type { Source, Take } from './take'
import { VoiceButton } from './voice-button'
import { VoiceError } from './voice-error'

/** The longest one recording runs before it stops itself. */
const LIMIT_MS = 5 * 60 * 1000

/** `onText` receives the words; `send` says the person asked to send them at once. `box` gets the
 * keyboard once a press has ended the dictation, for the person to read what was written. */
export function useDictation(onText: (text: string, send: boolean) => void, { box, sends = true, disabled = false }: {
  box: RefObject<HTMLTextAreaElement | null>
  /** Words may also be sent at once. */
  sends?: boolean
  disabled?: boolean
}) {
  const places = useVoicePlaces()
  const [phase, setPhase] = useState<Phase>('idle')
  const [level, setLevel] = useState(0)
  const [problem, setProblem] = useState<Error | null>(null)
  /** Who hears this dictation: a choice changed meanwhile holds from the next press. */
  const [source, setSource] = useState<Source | null>(null)
  /** The sound of a take whose words did not come is still held, to be asked for again. */
  const [held, setHeld] = useState<{ send: boolean } | null>(null)
  const take = useRef<Take | null>(null)
  const abort = useRef<AbortController | null>(null)
  /** Raised by a cancel, so a slow open or answer changes nothing. */
  const turn = useRef(0)
  const heard = useRef(false)
  const deliver = useRef(onText)
  useEffect(() => { deliver.current = onText })

  const release = () => { take.current?.close(); take.current = null }
  const cancel = useCallback(() => {
    turn.current += 1
    abort.current?.abort()
    release()
    setHeld(null)
    setProblem(null)
    setPhase('idle')
  }, [])
  useEffect(() => () => { turn.current += 1; abort.current?.abort(); release() }, [])

  /** `why`: it ended without a press. */
  const finish = useCallback(async (send: boolean, why: VoiceError | null = null) => {
    const open = take.current
    if (open === null) return
    const mine = turn.current
    setHeld(null)
    setProblem(null)
    setPhase('writing')
    const { signal } = abort.current = new AbortController()
    try {
      const words = await open.finish(signal)
      if (mine !== turn.current) return
      release()
      setPhase('idle')
      if (words !== '') deliver.current(words, send)
      else if (!heard.current) return setProblem(why ?? new VoiceError('nothingHeard'))
      setProblem(why)
      if (!send && why === null) requestAnimationFrame(() => box.current?.focus())
    } catch (error) {
      if (mine !== turn.current) return
      setPhase('idle')
      setProblem(error as Error)
      // Only Core's refusals can end otherwise the next time.
      if (error instanceof ApiError) setHeld({ send })
      else release()
    }
  }, [box])

  const start = async () => {
    const hears = places.dictation
    if (hears === null) return
    cancel()
    stopSpeaking()
    heard.current = false
    setSource(hears)
    if (hears.outside !== null && !navigator.onLine) return setProblem(new VoiceError('offline'))
    setPhase('opening')
    const mine = turn.current
    try {
      const opened = await hears.open({
        onWords: words => {
          if (mine !== turn.current) return
          heard.current = true
          deliver.current(words, false)
        },
        onStopped: why => { if (mine === turn.current) void finish(false, why) },
      })
      if (mine !== turn.current) return opened.close()
      take.current = opened
      setPhase('recording')
    } catch (error) {
      if (mine !== turn.current) return
      setPhase('idle')
      setProblem(error as Error)
    }
  }

  useEffect(() => {
    if (phase !== 'recording') return
    // Words that come while the person speaks need neither a meter nor an end.
    if (source?.keepsSound !== true) return
    const meter = setInterval(() => setLevel(take.current?.level() ?? 0), 80)
    const limit = setTimeout(() => void finish(false, new VoiceError('longest')), LIMIT_MS)
    return () => { clearInterval(meter); clearTimeout(limit) }
  }, [phase, source, finish])

  useEffect(() => {
    if (phase === 'idle') return
    // Before anything else hears it: Escape while recording means "throw it away".
    const escape = (event: KeyboardEvent) => {
      if (event.key !== 'Escape') return
      event.preventDefault()
      event.stopPropagation()
      cancel()
    }
    window.addEventListener('keydown', escape, true)
    return () => window.removeEventListener('keydown', escape, true)
  }, [phase, cancel])

  const button = <VoiceButton kind="dictation" places={places} on={phase === 'recording'}
    busy={phase === 'opening' || phase === 'writing' || (disabled && phase === 'idle')}
    onStart={() => void start()} onStop={() => void finish(false)} />
  const strip = source === null || (phase === 'idle' && problem === null) ? null : (
    <DictationStrip phase={phase} level={level} source={source} problem={problem}
      onSend={sends && source.keepsSound ? () => void finish(true) : null}
      onAgain={held === null ? null : () => {
        void finish(held.send)
        // The button pressed goes while the words are on their way, and they come into the box.
        box.current?.focus()
      }}
      onClose={() => { cancel(); returnFocus(box.current) }} />
  )
  return { button, strip, active: phase !== 'idle' }
}
