// One job: a spoken conversation: hear the person, hand over what they said, say the
// reply sentence by sentence as it arrives, and give way the moment they speak.
import { useQueryClient } from '@tanstack/react-query'
import { useCallback, useEffect, useRef, useState } from 'react'
import { ApiError } from '@/api/error'
import { takeTalk, talkIsOn } from './carried-talk'
import { useVoiceChoices } from './choices'
import { sentences, spoken, withoutCode } from './clean-text'
import { Microphone } from './microphone'
import { outside } from './provider-source'
import { useVoicePlaces } from './sources'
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
  /** The latest turn that ended, as the conversation keeps it: all there is of a reply that
   * streamed before this page was open. */
  readonly landed?: { readonly op: string; readonly text: string } | null
  /** The running turn waits for the person's permission. */
  readonly asks?: boolean
  /** Messages wait their turn: after a stop, only a press sends them. */
  readonly waits?: boolean
}

/** What came of words handed over to be sent. */
export type Handover =
  /** Not taken: they are still the caller's. `passing`: the reason is gone by itself in moments. */
  | { readonly kind: 'refused'; readonly passing: boolean }
  /** Acted on at once: no reply will come. */
  | { readonly kind: 'handled' }
  /** Taken, not yet delivered. Who took them keeps them for the person if that fails. */
  | { readonly kind: 'accepted'; readonly delivery: Promise<'delivered' | 'failed'> }

/** `stuck`: a recording is held whose words did not come. `failed`: the microphone is closed. */
export type TalkPhase = 'opening' | 'listening' | 'hearing' | 'writing' | 'sending' | 'waiting' | 'speaking' | 'stuck' | 'failed'

export type Talk = ReturnType<typeof useTalk>

/** One talk, from the press to its end; another press is another one. */
interface Run {
  readonly open: () => Promise<Microphone>
  /** Where it takes up: listening, or waiting for the reply to words already sent. */
  readonly from: 'listening' | 'sent'
  readonly problem: VoiceError | null
}

// Loudness of the microphone, after the browser's echo cancelling.
const SPEECH = 0.025
/** Louder than speech, so the reply's own echo does not interrupt it. */
const INTERRUPT = 0.07
const TICK_MS = 60
/** The most one tick adds. A page behind another one ticks once a second; one held up for longer
 * did not listen meanwhile, which proves no quiet. */
const LONGEST_TICK_MS = 1000
const START_MS = 150
const INTERRUPT_MS = 210
/** Quiet shorter than this is the space between words: nothing is said about it. */
const QUIET_MS = 600
/** The longest one recording runs. */
const LONGEST_MS = 5 * 60_000
/** A recording that heard nothing this long is started over, to stay small. */
const IDLE_MS = 20_000
/** How long words refused for a passing reason are offered again, about five seconds in all. */
const OFFER_WAITS_MS = [250, 500, 1000, 1500, 2000]
/** With no turn running this long after the words were delivered, no reply is on its way:
 * their turn ended without a word, or never came to run. */
const NO_ANSWER_MS = 3000
const OWNER = 'talk'

/** `running` is the turn running now, with or without a reply yet; `undefined` until that is known.
 * `send` hands words over; `keep` puts words that were never taken where the person can send them.
 * `threadId` is the conversation shown, `null` for one not made yet; `unsent` says that its first
 * words could not be sent. */
export function useTalk(reply: HeardReply, { threadId, unsent, running, send, keep }: {
  threadId: string | null
  unsent: boolean
  running: string | null | undefined
  send: (words: string) => Handover
  keep: (words: string) => void
}) {
  const client = useQueryClient()
  const speaking = useSpeaking()
  const places = useVoicePlaces()
  const { pause } = useVoiceChoices()
  const [run, setRun] = useState<Run | null>(null)
  const on = run !== null
  /** Ends all that the talk now on still waits for. */
  const ending = useRef<AbortController | null>(null)
  const [mic, setMic] = useState<'opening' | 'listening' | 'hearing' | 'writing' | 'sending' | 'sent' | 'stuck' | 'failed'>('opening')
  const [level, setLevel] = useState(0)
  const [problem, setProblem] = useState<Error | null>(null)
  const microphone = useRef<Microphone | null>(null)
  /** Closes it, unless the talk went on at another page. */
  const closing = useRef(() => {})
  /** Recordings finished so far: each has the ear begin again, however soon its words are done with. */
  const [takes, setTakes] = useState(0)
  /** The person paused: how much of the pause is left before their words go, 1 to 0, or `null`
   * when only their press sends them. */
  const [quiet, setQuiet] = useState<{ left: number | null } | null>(null)
  /** Milliseconds of quiet since the last sound. */
  const quietFor = useRef(0)
  /** What is being said goes by the person's press alone. */
  const [held, setHeld] = useState(false)
  /** A recording whose words did not come, and why it ended if nobody ended it. */
  const stuck = useRef<{ recording: Blob; why: VoiceError | null } | null>(null)
  /** Words written down and not taken yet. */
  const offered = useRef<string | null>(null)
  /** How far into each turn's text has been queued to be said. */
  const read = useRef<{ op: string | null; to: number }>({ op: null, to: 0 })
  /** A turn the person talked over: none of its later sentences are said. */
  const [muted, setMuted] = useState<{ reply: string | null; turn: string | null }>({ reply: null, turn: null })
  /** The turns shown or running when the words were taken; their replies are not theirs. */
  const [earlier, setEarlier] = useState<readonly (string | null)[]>([])
  /** The first language this device was found to have no voice for: told with that reply, not with each one. */
  const [told, setTold] = useState<{ op: string | null; problem: Error } | null>(null)

  const landed = reply.landed ?? null
  // The words of the turn waited for ran by before this page could hear them.
  const missed = mic === 'sent' && running === null && landed !== null && landed.op !== reply.op && !earlier.includes(landed.op)
  const heard = missed ? { op: landed.op, text: landed.text, done: true } : reply

  const talking = speaking.owner === OWNER
  const waiting = mic === 'sent' && !(heard.op !== null && !earlier.includes(heard.op) && heard.done)
  const phase: TalkPhase = mic !== 'listening' && mic !== 'sent' ? mic
    : talking ? 'speaking' : waiting ? 'waiting' : 'listening'

  const voiceProblem = speaking.failed === OWNER ? speaking.problem : null
  const voiceless = voiceProblem instanceof VoiceError && (voiceProblem.code === 'noArabicVoice' || voiceProblem.code === 'noEnglishVoice')
  if (on && voiceless && told === null) setTold({ op: heard.op, problem: voiceProblem })
  const note = told !== null && told.op === heard.op ? told.problem : voiceless ? null : voiceProblem

  const latest = useRef({ reply, heard, running, send, keep, pause, held, phase, wav: false })
  useEffect(() => { latest.current = { reply, heard, running, send, keep, pause, held, phase, wav: places.talk?.wav ?? false } })

  const interrupt = useCallback(() => {
    setMuted({ reply: latest.current.heard.op, turn: latest.current.running ?? null })
    stopSpeaking()
    // Words on their way go on: only the wait for a reply ends.
    setMic(now => now === 'sent' ? 'listening' : now)
  }, [])

  /** Words not taken yet go where the person can send them. */
  const giveBack = useCallback(() => {
    const words = offered.current
    offered.current = null
    if (words !== null) latest.current.keep(words)
  }, [])

  const close = useCallback(() => {
    if (microphone.current !== null) closing.current()
    microphone.current = null
  }, [])

  const stop = useCallback(() => {
    ending.current?.abort()
    giveBack()
    close()
    stopSpeaking()
    setRun(null)
  }, [giveBack, close])

  const begin = useCallback((next: Run) => {
    stop()
    stuck.current = null
    setProblem(null)
    setTold(null)
    setQuiet(null)
    setHeld(false)
    setEarlier([])
    setMuted({ reply: null, turn: null })
    setMic('opening')
    setRun(next)
  }, [stop])

  const start = () => {
    const hears = places.talk?.hears
    if (hears === undefined) return
    begin({
      open: async () => {
        if (outside(hears) !== null && !navigator.onLine) throw new VoiceError('offline')
        return Microphone.open()
      },
      from: 'listening', problem: null,
    })
    // Nothing said before this conversation is read out.
    read.current = { op: reply.op, to: reply.text.length }
  }

  useEffect(() => {
    const open = threadId === null ? null : takeTalk(threadId)
    if (open === null) return
    read.current = { op: null, to: 0 }
    begin({ open: async () => open, from: unsent ? 'listening' : 'sent', problem: unsent ? new VoiceError('notSent') : null })
    // Only the page's first words can have come from another one.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [threadId, begin])

  /** The microphone is closed and says why, until the person starts it again or ends the talk. */
  const fail = useCallback((why: Error) => {
    close()
    stopSpeaking()
    setQuiet(null)
    setProblem(why)
    setMic('failed')
  }, [close])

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
        setEarlier([shown.op, shown.landed?.op ?? null, under ?? null])
      }
      return taken
    }, (taken, tries) => taken.kind === 'refused' && taken.passing ? OFFER_WAITS_MS[tries - 1] ?? null : null, signal)
    if (answer.kind === 'handled') return 'listening'
    if (answer.kind === 'refused' || await answer.delivery === 'failed') throw new VoiceError('notSent')
    return 'sent'
  }, [])

  /** A recording as words, and on to the agent; or into the message box when `why` ended it. */
  const pass = useCallback(async (recording: Blob, signal: AbortSignal, why: VoiceError | null) => {
    stuck.current = null
    setProblem(null)
    setMic('writing')
    try {
      const words = await writeDown(recording, signal)
      if (why !== null) {
        if (words !== '') latest.current.keep(words)
        return fail(why)
      }
      if (words === '') setProblem(new VoiceError('nothingHeard'))
      const came = words === '' ? 'listening' : await handOver(words, signal)
      if (signal.aborted) return
      if (microphone.current === null) fail(new VoiceError('microphoneLost'))
      else setMic(came)
    } catch (error) {
      if (signal.aborted) return
      const written = offered.current !== null || error instanceof VoiceError
      giveBack()
      setProblem(error as Error)
      if (!written && error instanceof ApiError) {
        stuck.current = { recording, why }
        setMic('stuck')
      } else if (microphone.current === null) fail(error as Error)
      else setMic('listening')
    }
  }, [handOver, giveBack, fail])

  /** Ends what the person was saying. Nothing is set or sent once `signal` is aborted: a later
   * talk may be on by then. */
  const take = useCallback(async (open: Microphone, signal: AbortSignal, why: VoiceError | null = null) => {
    setTakes(now => now + 1)
    setQuiet(null)
    setHeld(false)
    setMic('writing')
    let recording: Blob
    try {
      recording = await open.finish(latest.current.wav)
    } catch (error) {
      if (signal.aborted) return
      setProblem(error as Error)
      setMic('listening')
      return
    }
    if (signal.aborted) return
    if (why !== null) close()
    await pass(recording, signal, why)
  }, [pass, close])

  useEffect(() => {
    if (run === null) return
    const mine = ending.current = new AbortController()
    run.open().then(opened => {
      if (mine.signal.aborted) return opened.close()
      microphone.current = opened
      closing.current = talkIsOn(opened)
      opened.onLost = () => {
        if (mine.signal.aborted) return
        const lost = new VoiceError('microphoneLost')
        const { phase: now } = latest.current
        if (now === 'hearing') void take(opened, mine.signal, lost)
        // Words on their way settle first, then it is told.
        else if (now === 'writing' || now === 'sending' || now === 'stuck') close()
        else fail(lost)
      }
      setProblem(run.problem)
      setMic(run.from)
    }, (error: Error) => {
      if (mine.signal.aborted) return
      setProblem(error)
      setMic('failed')
    })
    return () => {
      mine.abort()
      // The person left while these were still waiting to be taken.
      giveBack()
      close()
      stopSpeaking()
    }
  }, [run, take, fail, giveBack, close])

  useEffect(() => {
    if (!on || heard.op === null || heard.op === muted.reply) return
    if (read.current.op !== heard.op) read.current = { op: heard.op, to: 0 }
    const { parts, next } = sentences(withoutCode(heard.text), read.current.to, heard.done)
    read.current.to = next
    say(client, OWNER, parts.map(spoken))
  }, [client, on, heard.op, heard.text, heard.done, muted.reply])

  useEffect(() => {
    if (!on || !waiting || running !== null) return
    const timer = setTimeout(() => {
      setProblem(new VoiceError(latest.current.reply.waits === true ? 'stillWaits' : 'noAnswer'))
      setMic('listening')
    }, NO_ANSWER_MS)
    return () => clearTimeout(timer)
  }, [on, waiting, running])

  const opened = mic !== 'opening'
  // The ear: it records while it is the person's turn and watches for them otherwise.
  const ear = phase === 'listening' || phase === 'hearing' ? 'record' : phase === 'speaking' ? 'guard' : 'rest'
  useEffect(() => {
    const open = microphone.current
    const signal = ending.current?.signal
    if (run === null || open === null || signal === undefined) return
    let loud = 0
    let recorded = 0
    let speaks = false
    let gone = false
    let last = performance.now()
    quietFor.current = 0
    if (ear === 'record') open.record()
    const tick = setInterval(() => {
      const now = open.level()
      const at = performance.now()
      const passed = Math.min(at - last, LONGEST_TICK_MS)
      last = at
      setLevel(now)
      if (gone) return
      if (ear === 'guard') {
        loud = now > INTERRUPT ? loud + passed : 0
        if (loud >= INTERRUPT_MS) { gone = true; interrupt() }
      } else if (ear === 'record') {
        recorded += passed
        loud = now > SPEECH ? loud + passed : 0
        quietFor.current = now > SPEECH ? 0 : quietFor.current + passed
        if (!speaks && loud >= START_MS) {
          speaks = true
          setProblem(null)
          setMic('hearing')
        }
        if (!speaks) {
          if (recorded >= IDLE_MS) { recorded = 0; open.record() }
          return
        }
        const { pause: seconds, held: waits } = latest.current
        const enough = seconds === 0 || waits ? null : seconds * 1000
        const silence = quietFor.current
        setQuiet(silence < QUIET_MS ? null : { left: enough === null ? null : Math.max(0, 1 - silence / enough) })
        if (enough !== null && silence >= enough) { gone = true; void take(open, signal) }
        else if (recorded >= LONGEST_MS) { gone = true; void take(open, signal, new VoiceError('longest')) }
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

  /** Puts the end of the sentence off until the person's press, or lets the pause end it again. */
  const hold = () => {
    if (phase !== 'hearing') return
    quietFor.current = 0
    setHeld(now => !now)
  }
  const sendNow = () => {
    const open = microphone.current
    if (phase === 'hearing' && open !== null && ending.current !== null) void take(open, ending.current.signal)
  }
  /** Asks again for the words of the recording still held. */
  const again = () => {
    if (stuck.current !== null && ending.current !== null) void pass(stuck.current.recording, ending.current.signal, stuck.current.why)
  }
  /** Lets the held recording go. */
  const skip = () => {
    const why = stuck.current?.why ?? (microphone.current === null ? new VoiceError('microphoneLost') : null)
    stuck.current = null
    if (why !== null) return fail(why)
    setProblem(null)
    setMic('listening')
  }

  return {
    on, phase, level, places, quiet, held,
    problem: problem ?? note,
    /** The person stopped the voice of a turn that still runs. */
    silenced: running != null && running === muted.turn,
    /** What they said waits for the turn before it. */
    behind: phase === 'waiting' && running != null && earlier.includes(running),
    asks: reply.asks === true,
    /** Their own pause ends no sentence: only their press does. */
    byPress: pause === 0,
    start, stop, interrupt, hold, sendNow, again, skip,
  }
}
