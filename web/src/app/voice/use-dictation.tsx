// One job: speaking into a message box, from the press to the words.
import { useQueryClient } from '@tanstack/react-query'
import { useCallback, useEffect, useRef, useState } from 'react'
import { speechQuery, transcribe } from '@/api/speech'
import { DictationStrip, MicButton, type Phase } from './dictation-parts'
import { useEndListening } from './listening'
import { Microphone } from './microphone'
import { stopSpeaking } from './speaker'

/** The longest one recording runs before it stops itself. */
const LIMIT_MS = 5 * 60 * 1000

/** `onText` receives the words; `send` says the person asked to send them at once. */
export function useDictation(onText: (text: string, send: boolean) => void, { sends = true, label }: { sends?: boolean; label?: string } = {}) {
  const client = useQueryClient()
  const [phase, setPhase] = useState<Phase>('idle')
  const [level, setLevel] = useState(0)
  const [problem, setProblem] = useState<string | null>(null)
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
      setProblem((error as Error).message)
    }
  }

  const finish = useCallback(async (send: boolean) => {
    const open = microphone.current
    if (open === null) return
    const mine = turn.current
    setPhase('writing')
    abort.current = new AbortController()
    try {
      const audio = await open.finish(client.getQueryData(speechQuery.queryKey)?.listen_wav)
      release()
      const text = await transcribe(audio, abort.current.signal)
      if (mine !== turn.current) return
      setPhase('idle')
      if (text === '') setProblem('No words were heard. Try again, a little closer to the microphone.')
      else deliver.current(text, send)
    } catch (error) {
      if (mine !== turn.current) return
      release()
      setPhase('idle')
      setProblem((error as Error).message)
    }
  }, [client])

  // What was said so far is kept: it is written into the box.
  useEndListening(() => {
    if (phase === 'recording') void finish(false)
    else if (phase === 'opening') cancel()
  })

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

  const button = <MicButton phase={phase} label={label} onStart={() => void start()} onStop={() => void finish(false)} />
  const strip = phase === 'idle' && problem === null ? null : (
    <DictationStrip phase={phase} level={level} problem={problem}
      onSend={sends ? () => void finish(true) : null}
      onClose={() => phase === 'idle' ? setProblem(null) : cancel()} />
  )
  return { button, strip, start }
}
