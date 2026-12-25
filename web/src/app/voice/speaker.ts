// One job: saying sentences aloud in order, through the chosen provider or this
// device's own voices, and stopping at once when asked.
import { useSyncExternalStore } from 'react'
import { speak, speechQuery, type SpeechProvider } from '@/api/speech'
import { useMessages } from '@/i18n'
import type { QueryClient } from '@tanstack/react-query'
import { byLanguage } from './by-language'
import { within } from './clean-text'
import { deviceVoices, utter, voiceFor } from './device-voice'
import { voiceMessages } from './messages'
import { VoiceError } from './voice-error'

export interface Speaking {
  /** Who is being read: a message's id, or `talk`; `null` when silent. */
  readonly owner: string | null
  readonly problem: Error | null
  /** Whose reading failed with `problem`, or goes on without the parts it names. */
  readonly failed: string | null
}

const SILENT: Speaking = { owner: null, problem: null, failed: null }
let state = SILENT
const listeners = new Set<() => void>()
let queue: string[] = []
/** Raised by every stop: a sentence begun before it says nothing more. */
let generation = 0
let playing = false
/** Whom to hear instead of the chosen one: a provider for a sample, or this device alone. */
let instead: SpeechProvider | 'device' | null = null
let abort = new AbortController()
let halt: () => void = () => {}

function publish(next: Speaking) {
  state = next
  for (const listener of listeners) listener()
}

/** Silence, or only the voice of `owner` when one is named. */
export function stopSpeaking(owner?: string) {
  if (owner !== undefined && state.owner !== owner) return
  generation += 1
  queue = []
  playing = false
  abort.abort()
  abort = new AbortController()
  halt()
  if (state !== SILENT) publish(SILENT)
}

/** Adds `parts` to what `owner` is saying; another owner stops at once. */
export function say(client: QueryClient, owner: string, parts: readonly string[], using: SpeechProvider | 'device' | null = null) {
  const words = parts.filter(part => /[\p{L}\p{N}]/u.test(part))
  if (words.length === 0) return
  if (state.owner !== owner) {
    stopSpeaking()
    instead = using
    publish({ ...SILENT, owner })
  }
  queue.push(...words)
  if (!playing) void drain(client)
}

async function drain(client: QueryClient) {
  playing = true
  const mine = generation
  // The audio of the sentence after this one, fetched while this one plays.
  let ahead: { text: string; audio: Promise<Blob> } | null = null
  try {
    const speech = instead === null ? await client.ensureQueryData(speechQuery).catch(() => null) : null
    const provider = instead === 'device' ? null : instead ?? speech?.providers.find(item => item.id === speech.speak) ?? null
    if (provider === null) await deviceVoices()
    if (mine !== generation) return
    if (provider !== null) queue = queue.flatMap(part => within(part, provider.max_chars))
    while (mine === generation && queue.length > 0) {
      const text = queue.shift()!
      if (provider === null) {
        await sayHere(text, mine)
        continue
      }
      const audio = ahead?.text === text ? ahead.audio : speak(text, provider.id, abort.signal)
      const following = queue.length > 0 ? within(queue[0], provider.max_chars)[0] : null
      ahead = following === null ? null : { text: following, audio: speak(following, provider.id, abort.signal) }
      ahead?.audio.catch(() => {})
      const blob = await audio
      if (mine !== generation) return
      await play(blob, provider.speed)
    }
    if (mine === generation) publish(state.problem === null ? SILENT : { ...state, owner: null })
  } catch (error) {
    if (mine !== generation) return
    queue = []
    publish({ owner: null, failed: state.owner, problem: error instanceof Error ? error : new VoiceError('replyNotRead', { cause: error }) })
  } finally {
    if (mine === generation) playing = false
  }
}

function play(blob: Blob, rate: number) {
  return new Promise<void>((resolve, reject) => {
    const url = URL.createObjectURL(blob)
    const audio = new Audio(url)
    audio.defaultPlaybackRate = rate
    audio.playbackRate = rate
    const done = () => { URL.revokeObjectURL(url); resolve() }
    halt = () => { audio.pause(); done() }
    audio.onended = done
    const failed = (cause: unknown) => { URL.revokeObjectURL(url); reject(new VoiceError('audioNotPlayed', { cause })) }
    audio.onerror = failed
    audio.play().catch(failed)
  })
}

/** Each part in its own language's voice. A part no voice here speaks is left out, and that is told. */
async function sayHere(text: string, mine: number) {
  for (const part of byLanguage(text)) {
    if (mine !== generation) return
    const voice = voiceFor(part.language)
    if (voice !== undefined) await utter(part.text, voice, stop => { halt = stop })
    else if (state.problem === null) {
      publish({ ...state, failed: state.owner, problem: new VoiceError(part.language === 'ar' ? 'noArabicVoice' : 'noEnglishVoice') })
    }
  }
}

/** `error` is `problem` in the reader's language, for a line of text. */
export function useSpeaking(): Speaking & { readonly error: string | null } {
  const t = useMessages(voiceMessages)
  const now = useSyncExternalStore(
    listener => { listeners.add(listener); return () => listeners.delete(listener) },
    () => state,
  )
  return { ...now, error: now.problem instanceof VoiceError ? t(now.problem.code) : now.problem?.message ?? null }
}
