// One job: a spoken conversation: hear the person, send what they said, say the
// reply sentence by sentence as it arrives, and give way the moment they speak.
import { tr } from '@/i18n'
import { useQueryClient } from '@tanstack/react-query'
import { useCallback, useEffect, useRef, useState } from 'react'
import { speechQuery, transcribe } from '@/api/speech'
import { sentences, spoken } from './clean-text'
import { useEndListening } from './listening'
import { Microphone } from './microphone'
import { say, stopSpeaking, useSpeaking } from './speaker'

/** The reply of the turn now shown: its turn and all of its text so far. */
export interface HeardReply {
  readonly op: string | null
  readonly text: string
  /** The turn has no more to say. */
  readonly done: boolean
}

export type TalkPhase = 'opening' | 'listening' | 'hearing' | 'writing' | 'waiting' | 'speaking' | 'failed'

// Loudness of the microphone, after the browser's echo cancelling.
const SPEECH = 0.025
/** Louder than speech, so the reply's own echo does not interrupt it. */
const INTERRUPT = 0.07
const TICK_MS = 60
const START_TICKS = 3
const INTERRUPT_TICKS = 4
/** Silence that ends what the person was saying. */
const PAUSE_TICKS = 22
const LONGEST_TICKS = 60_000 / TICK_MS
/** A recording that heard nothing this long is started over, to stay small. */
const IDLE_TICKS = 20_000 / TICK_MS
const OWNER = 'talk'

/** `send` answers whether the words were taken. */
export function useTalk(reply: HeardReply, send: (words: string) => boolean) {
  const client = useQueryClient()
  const speaking = useSpeaking()
  const [on, setOn] = useState(false)
  const [mic, setMic] = useState<'opening' | 'listening' | 'hearing' | 'writing' | 'sent' | 'failed'>('opening')
  const [level, setLevel] = useState(0)
  const [problem, setProblem] = useState<string | null>(null)
  const microphone = useRef<Microphone | null>(null)
  const sender = useRef(send)
  useEffect(() => { sender.current = send })
  /** How far into each turn's text has been queued to be said. */
  const read = useRef<{ op: string | null; to: number }>({ op: null, to: 0 })
  /** A turn the person talked over: none of its later sentences are said. */
  const muted = useRef<string | null>(null)
  /** The turn shown when the words were sent; its reply is not theirs. */
  const [before, setBefore] = useState<string | null>(null)
  const latest = useRef(reply)
  useEffect(() => { latest.current = reply })

  const talking = speaking.owner === OWNER
  const waiting = mic === 'sent' && (reply.op === before || !reply.done)
  const phase: TalkPhase = mic === 'failed' || mic === 'opening' || mic === 'writing' || mic === 'hearing' ? mic
    : talking ? 'speaking' : waiting ? 'waiting' : 'listening'

  const interrupt = useCallback(() => {
    muted.current = latest.current.op
    stopSpeaking()
    setMic('listening')
  }, [])

  const stop = useCallback(() => {
    microphone.current?.close()
    microphone.current = null
    stopSpeaking()
    setOn(false)
  }, [])

  useEndListening(() => { if (on) stop() })

  const start = useCallback(() => {
    stopSpeaking()
    setProblem(null)
    setMic('opening')
    setOn(true)
    // Nothing said before this conversation is read out.
    read.current = { op: latest.current.op, to: latest.current.text.length }
  }, [])

  useEffect(() => {
    if (!on) return
    let ended = false
    Microphone.open().then(opened => {
      if (ended) return opened.close()
      microphone.current = opened
      setMic('listening')
    }, (error: Error) => {
      if (ended) return
      setProblem(error.message)
      setMic('failed')
    })
    return () => { ended = true; microphone.current?.close(); microphone.current = null; stopSpeaking() }
  }, [on])

  useEffect(() => {
    if (!on || reply.op === null || reply.op === muted.current) return
    if (read.current.op !== reply.op) read.current = { op: reply.op, to: 0 }
    // Code is blanked in place, so a place in the text stays the same as more arrives.
    const text = reply.text.replace(/```[\s\S]*?(```|$)/g, block => ' '.repeat(block.length))
    const { parts, next } = sentences(text, read.current.to, reply.done)
    read.current.to = next
    say(client, OWNER, parts.map(spoken).filter(part => /[\p{L}\p{N}]/u.test(part)))
  }, [client, on, reply.op, reply.text, reply.done])

  const opened = mic !== 'opening'
  // The ear: it records while it is the person's turn and watches for them otherwise.
  const ear = phase === 'listening' || phase === 'hearing' ? 'record' : phase === 'speaking' ? 'guard' : 'rest'
  useEffect(() => {
    const open = microphone.current
    if (!on || open === null) return
    let loud = 0
    let quiet = 0
    let ticks = 0
    let heard = false
    let gone = false
    if (ear === 'record') open.record()
    const finish = async () => {
      setMic('writing')
      try {
        const words = await transcribe(await open.finish(client.getQueryData(speechQuery.queryKey)?.listen_wav))
        if (microphone.current !== open) return
        setBefore(latest.current.op)
        if (words === '') return setMic('listening')
        if (sender.current(words)) return setMic('sent')
        setProblem(tr('voice.thatCouldNotBeSentCheckThe'))
        setMic('listening')
      } catch (error) {
        if (microphone.current !== open) return
        setProblem((error as Error).message)
        setMic('listening')
      }
    }
    const tick = setInterval(() => {
      const now = open.level()
      setLevel(now)
      if (gone) return
      if (ear === 'guard') {
        loud = now > INTERRUPT ? loud + 1 : 0
        if (loud >= INTERRUPT_TICKS) { gone = true; interrupt() }
      } else if (ear === 'record') {
        ticks += 1
        loud = now > SPEECH ? loud + 1 : 0
        quiet = now > SPEECH ? 0 : quiet + 1
        if (!heard && loud >= START_TICKS) {
          heard = true
          setProblem(null)
          setMic('hearing')
        }
        if (heard && (quiet >= PAUSE_TICKS || ticks >= LONGEST_TICKS)) { gone = true; void finish() }
        else if (!heard && ticks >= IDLE_TICKS) { ticks = 0; open.record() }
      }
    }, TICK_MS)
    return () => clearInterval(tick)
  }, [on, ear, opened, interrupt, client])

  useEffect(() => {
    if (!on) return
    const escape = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || event.defaultPrevented) return
      event.preventDefault()
      if (talking) interrupt()
      else stop()
    }
    window.addEventListener('keydown', escape)
    return () => window.removeEventListener('keydown', escape)
  }, [on, talking, interrupt, stop])

  return { on, phase, level, problem: speaking.failed === OWNER ? speaking.error : problem, start, stop, interrupt }
}
