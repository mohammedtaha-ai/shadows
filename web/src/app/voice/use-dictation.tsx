// One job: speaking into a message box, from the press to the words.
import { useQueryClient } from '@tanstack/react-query'
import { useCallback, useEffect, useRef, useState } from 'react'
import { speechQuery } from '@/api/speech'
import { DictationStrip, MicButton, type Phase } from './dictation-parts'
import { Microphone } from './microphone'
import { stopSpeaking } from './speaker'
import { VoiceError } from './voice-error'
import { writeDown } from './write-down'

/** The longest one recording runs before it stops itself. */
const LIMIT_MS = 5 * 60 * 1000

/** `onText` receives the words; `send` says the person asked to send them at once. */
export function useDictation(onText: (text: string, send: boolean) => void, { sends = true } = {}) {
  const client = useQueryClient()
  const [phase, setPhase] = useState<Phase>('idle')
  const [level, setLevel] = useState(0)
  const [problem, setProblem] = useState<Error | null>(null)
  const microphone = useRef<Microphone | null>(null)
  const abort = useRef<AbortController | null>(null)
  /** Raised by a cancel, so a slow open or answer changes nothing. */
  const turn = useRef(0)
  const deliver = useRef(onText)
  useEffect(() => { deliver.current = onText })

  const release = () => { microphone.current?.close(); microphone.current = null }
  const cancel = useCallback(() => {
    turn.current += 1
    abort.current?.abort()
    release()
    setPhase('idle')
  }, [])
  useEffect(() => () => { turn.current += 1; abort.current?.abort(); release() }, [])

  const start = async () => {
    stopSpeaking()
    setProblem(null)
    setPhase('opening')
    const mine = ++turn.current
    try {
      const opened = await Microphone.open()
      if (mine !== turn.current) return opened.close()
      microphone.current = opened
      opened.record()
      setPhase('recording')
    } catch (error) {
      if (mine !== turn.current) return
      setPhase('idle')
      setProblem(error as Error)
    }
  }

  const finish = useCallback(async (send: boolean) => {
    const open = microphone.current
    if (open === null) return
    const mine = turn.current
    setPhase('writing')
    const { signal } = abort.current = new AbortController()
    try {
      const audio = await open.finish(client.getQueryData(speechQuery.queryKey)?.listen_wav)
      // Given up while the sound was closing: a new recording may hold the microphone by now.
      if (mine !== turn.current) return
      release()
      const text = await writeDown(audio, signal)
      if (mine !== turn.current) return
      setPhase('idle')
      if (text === '') setProblem(new VoiceError('nothingHeard'))
      else deliver.current(text, send)
    } catch (error) {
      if (mine !== turn.current) return
      release()
      setPhase('idle')
      setProblem(error as Error)
    }
  }, [client])

  useEffect(() => {
    if (phase !== 'recording') return
    const meter = setInterval(() => setLevel(microphone.current?.level() ?? 0), 80)
    const limit = setTimeout(() => void finish(false), LIMIT_MS)
    return () => { clearInterval(meter); clearTimeout(limit) }
  }, [phase, finish])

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

  const button = <MicButton phase={phase} onStart={() => void start()} onStop={() => void finish(false)} />
  const strip = phase === 'idle' && problem === null ? null : (
    <DictationStrip phase={phase} level={level} problem={problem}
      onSend={sends ? () => void finish(true) : null}
      onClose={() => phase === 'idle' ? setProblem(null) : cancel()} />
  )
  return { button, strip, active: phase !== 'idle' }
}
