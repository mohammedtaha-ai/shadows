// One job: the one live call this window can have: opening it, what the voice may do through
// it, and what the person sees of it.
import { useSyncExternalStore } from 'react'
import { openLiveCall } from '@/api/speech'
import { getThread } from '@/api/threads'
import { stopSpeaking } from '@/app/voice'
import { Behind, type Outcome } from './behind'
import { Line } from './line'
import { Sound } from './sound'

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
  readonly phase: 'calling' | 'talking' | 'ended'
  readonly muted: boolean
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
let parts: { sound: Sound; line: Line; behind: Behind } | null = null
/** Raised by every call begun or ended: what an earlier one still awaits changes nothing. */
let generation = 0
let silence: ReturnType<typeof setTimeout> | undefined
const listeners = new Set<() => void>()

function show(next: LiveCall | null) {
  now = next
  for (const listener of listeners) listener()
}

function change(next: Partial<LiveCall>) {
  if (now !== null) show({ ...now, ...next })
}

export function useLiveCall(): LiveCall | null {
  return useSyncExternalStore(
    listener => { listeners.add(listener); return () => listeners.delete(listener) },
    () => now,
  )
}

/** Loudness now of whoever speaks, and whether it is the voice. */
export function heardNow(): { level: number; voice: boolean } {
  return parts === null ? { level: 0, voice: false } : { level: parts.sound.level(), voice: parts.sound.speaking }
}

export async function startCall(threadId: string): Promise<void> {
  endCall()
  stopSpeaking()
  const mine = ++generation
  const current = () => mine === generation
  show({ threadId, projectId: null, agent: null, phase: 'calling', muted: false, working: false, said: [], problem: null })
  let sound: Sound | null = null
  try {
    let line: Line | null = null
    sound = await Sound.open(pcm => line?.hear(pcm))
    if (!current()) return sound.close()
    const [call, thread] = await Promise.all([openLiveCall(threadId), getThread(threadId)])
    if (!current()) return sound.close()
    const voice = sound
    change({ agent: call.agent, projectId: thread.project_id })
    line = new Line(call, {
      ready: () => { change({ phase: 'talking' }); quiet() },
      audio: pcm => voice.play(pcm),
      interrupted: () => voice.hush(),
      words: (id, by, text) => { quiet(); hearWords(id, by, text) },
      asks: (callId, tool, input) => {
        void perform(tool, input).then(result => line?.answer(callId, tool, result))
      },
      ended: problem => { if (current()) finish(problem) },
    })
    const behind = new Behind(threadId, call.agent, {
      working: working => { if (current() && now?.working !== working) change({ working }) },
      news: text => line?.tell(text),
    })
    parts = { sound: voice, line, behind }
  } catch (error) {
    sound?.close()
    if (current()) finish(error instanceof Error ? error.message : 'The call could not be opened.')
  }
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
  parts?.sound.close()
  parts = null
  if (problem === null) show(null)
  else change({ phase: 'ended', problem, working: false })
}

function quiet() {
  clearTimeout(silence)
  silence = setTimeout(() => {
    const line = parts?.line
    finish('Nobody spoke for ten minutes, so the call was ended.')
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
  const word = (name: string) => typeof input[name] === 'string' ? input[name].trim() : ''
  if (behind === undefined) return { error: 'The call has ended.' }
  try {
    switch (tool) {
      case 'ask_agent':
        return word('request') === '' ? { error: 'The request is empty.' } : await behind.ask(word('request'))
      case 'check_progress': return await behind.progress()
      case 'stop_agent': return await behind.stop()
      case 'answer_question': return await behind.choose(word('question_id'), word('choice'))
      default: return { error: 'There is no such tool.' }
    }
  } catch (error) {
    return { error: error instanceof Error ? error.message : 'That did not work.' }
  }
}
