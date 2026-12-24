// One job: a spoken conversation: hear the person, hand over what they said, say the
// reply sentence by sentence as it arrives, and give way the moment they speak.
import { useQueryClient } from '@tanstack/react-query'
import { useCallback, useEffect, useRef, useState } from 'react'
import { speechQuery } from '@/api/speech'
import { sentences, spoken, withoutCode } from './clean-text'
import { Microphone } from './microphone'
import { say, stopSpeaking, useSpeaking } from './speaker'
import { tryAgain } from './try-again'
import { VoiceError } from './voice-error'
import { writeDown } from './write-down'

/** The reply of the turn now shown: its turn and all of its text so far. */
export interface HeardReply {
  readonly op: string | null
  readonly text: string
  /** The turn has no more to say. */
  readonly done: boolean
}

/** What came of words handed over to be sent. */
export type Handover =
  /** Not taken: they are still the caller's. `passing`: the reason is gone by itself in moments. */
  | { readonly kind: 'refused'; readonly passing: boolean }
  /** Acted on at once: no reply will come. */
  | { readonly kind: 'handled' }
  /** Taken, not yet delivered. Who took them keeps them for the person if that fails. */
  | { readonly kind: 'accepted'; readonly delivery: Promise<'delivered' | 'failed'> }

export type TalkPhase = 'opening' | 'listening' | 'hearing' | 'writing' | 'sending' | 'waiting' | 'speaking' | 'failed'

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
/** How long words refused for a passing reason are offered again, about five seconds in all. */
const OFFER_WAITS_MS = [250, 500, 1000, 1500, 2000]
/** With no turn running this long after the words were delivered, no reply is on its way:
 * their turn ended without a word, or never came to run. */
const NO_ANSWER_MS = 3000
const OWNER = 'talk'

/** `running` is the turn running now, with or without a reply yet. `send` hands words over;
 * `keep` puts words that were never taken where the person can send them. */
export function useTalk(reply: HeardReply, { running, send, keep }: {
  running: string | null
  send: (words: string) => Handover
  keep: (words: string) => void
}) {
  const client = useQueryClient()
  const speaking = useSpeaking()
  /** The conversation now on, each with its own number; 0 is none. */
  const [run, setRun] = useState(0)
  const on = run !== 0
  const runs = useRef(0)
  /** Ends all that the conversation now on still waits for. */
  const ending = useRef<AbortController | null>(null)
  const [mic, setMic] = useState<'opening' | 'listening' | 'hearing' | 'writing' | 'sending' | 'sent' | 'failed'>('opening')
  const [level, setLevel] = useState(0)
  const [problem, setProblem] = useState<Error | null>(null)
  const microphone = useRef<Microphone | null>(null)
  /** Recordings finished so far: each has the ear begin again, however soon its words are done with. */
  const [takes, setTakes] = useState(0)
  /** Words written down and not taken yet. */
  const offered = useRef<string | null>(null)
  /** How far into each turn's text has been queued to be said. */
  const read = useRef<{ op: string | null; to: number }>({ op: null, to: 0 })
  /** A turn the person talked over: none of its later sentences are said. */
  const muted = useRef<string | null>(null)
  /** The turns shown or running when the words were taken; their replies are not theirs. */
  const [earlier, setEarlier] = useState<readonly (string | null)[]>([])
  const latest = useRef({ reply, running, send, keep })
  useEffect(() => { latest.current = { reply, running, send, keep } })

  const talking = speaking.owner === OWNER
  const waiting = mic === 'sent' && !(reply.op !== null && !earlier.includes(reply.op) && reply.done)
  const phase: TalkPhase = mic !== 'listening' && mic !== 'sent' ? mic
    : talking ? 'speaking' : waiting ? 'waiting' : 'listening'

  const interrupt = useCallback(() => {
    muted.current = latest.current.reply.op
    stopSpeaking()
    // Words on their way go on: only the wait for a reply ends.
    setMic(now => now === 'sent' ? 'listening' : now)
  }, [])

  const stop = useCallback(() => {
    ending.current?.abort()
    const words = offered.current
    offered.current = null
    if (words !== null) latest.current.keep(words)
    microphone.current?.close()
    microphone.current = null
    stopSpeaking()
    setRun(0)
  }, [])

  const start = useCallback(() => {
    stop()
    setProblem(null)
    setMic('opening')
    runs.current += 1
    setRun(runs.current)
    // Nothing said before this conversation is read out.
    read.current = { op: latest.current.reply.op, to: latest.current.reply.text.length }
  }, [stop])

  useEffect(() => {
    if (run === 0) return
    const mine = ending.current = new AbortController()
    Microphone.open().then(opened => {
      if (mine.signal.aborted) return opened.close()
      microphone.current = opened
      setMic('listening')
    }, (error: Error) => {
      if (mine.signal.aborted) return
      setProblem(error)
      setMic('failed')
    })
    return () => {
      mine.abort()
      // The person left while these were still waiting to be taken.
      const words = offered.current
      offered.current = null
      if (words !== null) latest.current.keep(words)
      microphone.current?.close()
      microphone.current = null
      stopSpeaking()
    }
  }, [run])

  useEffect(() => {
    if (!on || reply.op === null || reply.op === muted.current) return
    if (read.current.op !== reply.op) read.current = { op: reply.op, to: 0 }
    const { parts, next } = sentences(withoutCode(reply.text), read.current.to, reply.done)
    read.current.to = next
    say(client, OWNER, parts.map(spoken).filter(part => /[\p{L}\p{N}]/u.test(part)))
  }, [client, on, reply.op, reply.text, reply.done])

  useEffect(() => {
    if (!on || !waiting || running !== null) return
    const timer = setTimeout(() => { setProblem(new VoiceError('noAnswer')); setMic('listening') }, NO_ANSWER_MS)
    return () => clearTimeout(timer)
  }, [on, waiting, running])

  /** Hands `words` over once they are taken; resolves when they are delivered, or need no delivery. */
  const handOver = useCallback(async (words: string, signal: AbortSignal): Promise<'sent' | 'listening'> => {
    offered.current = words
    setMic('sending')
    const answer = await tryAgain(() => {
      const { reply: shown, running: under, send: offer } = latest.current
      const taken = offer(words)
      // From here on they are the sender's: ending the conversation must not bring them back.
      if (taken.kind !== 'refused') {
        offered.current = null
        setEarlier([shown.op, under])
      }
      return taken
    }, (taken, tries) => taken.kind === 'refused' && taken.passing ? OFFER_WAITS_MS[tries - 1] ?? null : null, signal)
    if (answer.kind === 'handled') return 'listening'
    if (answer.kind === 'refused' || await answer.delivery === 'failed') throw new VoiceError('notSent')
    return 'sent'
  }, [])

  /** From the end of what the person said to the wait for its reply. Nothing is set or sent
   * once `signal` is aborted: a later conversation may be on by then. */
  const take = useCallback(async (open: Microphone, signal: AbortSignal) => {
    setTakes(now => now + 1)
    setMic('writing')
    try {
      const recording = await open.finish(client.getQueryData(speechQuery.queryKey)?.listen_wav)
      signal.throwIfAborted()
      const words = await writeDown(recording, signal)
      const came = words === '' ? 'listening' : await handOver(words, signal)
      if (!signal.aborted) setMic(came)
    } catch (error) {
      if (signal.aborted) return
      const words = offered.current
      offered.current = null
      if (words !== null) latest.current.keep(words)
      setProblem(error as Error)
      setMic('listening')
    }
  }, [client, handOver])

  const opened = mic !== 'opening'
  // The ear: it records while it is the person's turn and watches for them otherwise.
  const ear = phase === 'listening' || phase === 'hearing' ? 'record' : phase === 'speaking' ? 'guard' : 'rest'
  useEffect(() => {
    const open = microphone.current
    const signal = ending.current?.signal
    if (run === 0 || open === null || signal === undefined) return
    let loud = 0
    let quiet = 0
    let ticks = 0
    let heard = false
    let gone = false
    if (ear === 'record') open.record()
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
        if (heard && (quiet >= PAUSE_TICKS || ticks >= LONGEST_TICKS)) { gone = true; void take(open, signal) }
        else if (!heard && ticks >= IDLE_TICKS) { ticks = 0; open.record() }
      }
    }, TICK_MS)
    return () => clearInterval(tick)
  }, [run, ear, opened, takes, interrupt, take])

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

  return { on, phase, level, problem: problem ?? (speaking.failed === OWNER ? speaking.problem : null), start, stop, interrupt }
}
