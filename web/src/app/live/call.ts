// One job: the one live call this window can have: opening it, what the voice may do through
// it, and what the person sees of it.
import { tr } from '@/i18n'
import { useSyncExternalStore } from 'react'
import { keepSpoken, openLiveCall } from '@/api/speech'
import { getThread } from '@/api/threads'
import { endListening, stopSpeaking } from '@/app/voice'
import { Behind, type Outcome } from './behind'
import { Line } from './line'
import { Sound } from './sound'
import { Talk } from './talk'

export interface Said {
  readonly id: string
  readonly by: 'person' | 'voice'
  readonly text: string
}

export interface LiveCall {
  readonly threadId: string
  readonly projectId: string | null
  /** Who is on the other end; null until the call opens. */
  readonly agent: string | null
  /** The person's own agent it is; null for the Planner and the Designer. */
  readonly profile: string | null
  readonly phase: 'calling' | 'talking' | 'ended'
  readonly muted: boolean
  /** The connection dropped and the call is being joined again. */
  readonly reconnecting: boolean
  /** The agent works behind the voice. */
  readonly working: boolean
  /** The latest words of both, oldest first. */
  readonly said: readonly Said[]
  readonly problem: string | null
}

/** A call nobody speaks in ends by itself, so a microphone is not left open. */
const SILENCE_MS = 10 * 60_000
const KEPT = 6

let now: LiveCall | null = null
let parts: { sound: Sound; line: Line; behind: Behind; talk: Talk } | null = null
/** Raised by every call begun or ended: what an earlier one still awaits changes nothing. */
let generation = 0
let silence: ReturnType<typeof setTimeout> | undefined
const listeners = new Set<() => void>()

const pulses = new Set<() => void>()
/** Called ten times a second during a call, also while this window is hidden. */
export function onPulse(listener: () => void) {
  pulses.add(listener)
  return () => { pulses.delete(listener) }
}

export function onCall(listener: () => void) {
  listeners.add(listener)
  return () => { listeners.delete(listener) }
}

export const currentCall = () => now

function show(next: LiveCall | null) {
  now = next
  for (const listener of listeners) listener()
}

function change(next: Partial<LiveCall>) {
  if (now !== null) show({ ...now, ...next })
}

export function useLiveCall(): LiveCall | null {
  return useSyncExternalStore(onCall, currentCall)
}

/** How loud whoever speaks is now, as the eye expects it, and whether that is the voice. */
export function heardNow(): { loudness: number; voice: boolean } {
  if (parts === null) return { loudness: 0, voice: false }
  // Speech sits low on a linear scale; the root lifts it into view.
  return { loudness: Math.min(1, Math.sqrt(parts.sound.level()) * 1.8), voice: parts.sound.speaking }
}

/** `microphoneOpen` is told when the window has its microphone. */
export async function startCall(threadId: string, microphoneOpen?: () => void): Promise<void> {
  endCall()
  stopSpeaking()
  endListening()
  const mine = ++generation
  const current = () => mine === generation
  show({ threadId, projectId: null, agent: null, profile: null, phase: 'calling', muted: false, reconnecting: false, working: false, said: [], problem: null })
  let sound: Sound | null = null
  try {
    let line: Line | null = null
    sound = await Sound.open(pcm => line?.hear(pcm), () => { for (const pulse of pulses) pulse() }, () => {
      if (!current()) return
      finish(tr('live.microphoneGone'))
      line?.hangUp()
    })
    if (!current()) return sound.close()
    microphoneOpen?.()
    const [call, thread] = await Promise.all([openLiveCall(threadId), getThread(threadId)])
    if (!current()) return sound.close()
    const voice = sound
    change({ agent: call.agent, profile: thread.profile, projectId: thread.project_id })
    const talk = new Talk((commandId, by, text) => keepSpoken(threadId, commandId, by, text), () => {
      if (current()) change({ problem: tr('live.wordsNotKept') })
    })
    line = new Line(call, {
      ready: () => { change({ phase: 'talking', reconnecting: false }); quiet() },
      lost: () => change({ reconnecting: true }),
      audio: pcm => voice.play(pcm),
      interrupted: () => voice.hush(),
      words: (id, by, text) => { quiet(); hearWords(id, by, text); talk.hear(id, by, text) },
      said: id => talk.over(id),
      asks: (callId, tool, input) => {
        void perform(tool, input).then(result => line?.answer(callId, tool, result))
      },
      ended: problem => { if (current()) finish(problem) },
    })
    const behind = new Behind(threadId, call.agent, {
      working: working => {
        if (!current() || now?.working === working) return
        change({ working })
        quiet()
      },
      news: text => line?.tell(text),
    })
    parts = { sound: voice, line, behind, talk }
  } catch (error) {
    sound?.close()
    if (current()) finish(error instanceof Error ? error.message : tr('live.notOpened'))
  }
}

/** Says why no call could be made, where the call would be. */
export function refuseCall(problem: string) {
  endCall()
  show({ threadId: '', projectId: null, agent: null, profile: null, phase: 'ended', muted: false, reconnecting: false, working: false, said: [], problem })
}

export function endCall() {
  if (now === null) return
  const line = parts?.line
  finish(null)
  line?.hangUp()
}

export function toggleMute() {
  if (parts === null || now === null) return
  const muted = !now.muted
  parts.sound.muted = muted
  if (muted) parts.line.pause()
  change({ muted })
}

/** A call that failed stays on screen with its reason until it is dismissed. */
function finish(problem: string | null) {
  generation += 1
  clearTimeout(silence)
  parts?.behind.close()
  void parts?.talk.settle()
  parts?.sound.close()
  parts = null
  if (problem === null) show(null)
  else change({ phase: 'ended', problem, reconnecting: false, working: false })
}

/** Counts the silence from now; while the agent works the person waits, so it is not counted. */
function quiet() {
  clearTimeout(silence)
  if (now?.working) return
  silence = setTimeout(() => {
    const line = parts?.line
    finish(tr('live.nobodySpoke'))
    line?.hangUp()
  }, SILENCE_MS)
}

function hearWords(id: string, by: Said['by'], text: string) {
  if (now === null) return
  const at = now.said.findIndex(said => said.id === id)
  const said = at < 0
    ? [...now.said, { id, by, text }].slice(-KEPT)
    : now.said.map((one, index) => index === at ? { ...one, text: one.text + text } : one)
  change({ said })
}

/** What the voice asked for. A failure is an answer too: the voice says it. */
async function perform(tool: string, input: Record<string, unknown>): Promise<Outcome> {
  const behind = parts?.behind
  const talk = parts?.talk
  const word = (name: string) => typeof input[name] === 'string' ? input[name].trim() : ''
  if (behind === undefined) return { error: 'The call has ended.' }
  try {
    switch (tool) {
      case 'ask_agent':
        if (word('request') === '') return { error: 'The request is empty.' }
        // The agent is told what led to the request; a write that waits does not hold it up.
        await Promise.race([talk?.settle('person'), new Promise(resolve => setTimeout(resolve, 800))])
        return await behind.ask(word('request'))
      case 'check_progress': return await behind.progress()
      case 'stop_agent': return await behind.stop()
      case 'answer_question': return await behind.choose(word('question_id'), word('choice'))
      default: return { error: 'There is no such tool.' }
    }
  } catch (error) {
    return { error: error instanceof Error ? error.message : 'That did not work.' }
  }
}
