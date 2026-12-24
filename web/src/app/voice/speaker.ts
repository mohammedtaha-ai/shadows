// One job: saying sentences aloud in order, through the chosen provider or the
// system's own voice, and stopping at once when asked.
import { useSyncExternalStore } from 'react'
import { speak, speechQuery, type SpeechProvider } from '@/api/speech'
import { useMessages } from '@/i18n'
import type { QueryClient } from '@tanstack/react-query'
import { within } from './clean-text'
import { voiceMessages } from './messages'
import { VoiceError } from './voice-error'

export interface Speaking {
  /** Who is being read: a message's id, or `talk`; `null` when silent. */
  readonly owner: string | null
  readonly problem: Error | null
  /** Whose reading failed with `problem`. */
  readonly failed: string | null
}

const SILENT: Speaking = { owner: null, problem: null, failed: null }
let state = SILENT
const listeners = new Set<() => void>()
let queue: string[] = []
/** Raised by every stop: a sentence begun before it says nothing more. */
let generation = 0
let playing = false
/** The provider to hear instead of the chosen one, for a sample. */
let sample: SpeechProvider | null = null
let abort = new AbortController()
let halt: () => void = () => {}

function publish(next: Speaking) {
  state = next
  for (const listener of listeners) listener()
}

export function stopSpeaking() {
  generation += 1
  queue = []
  playing = false
  abort.abort()
  abort = new AbortController()
  halt()
  if (state !== SILENT) publish(SILENT)
}

/** Adds `parts` to what `owner` is saying; another owner stops at once. */
export function say(client: QueryClient, owner: string, parts: readonly string[], using: SpeechProvider | null = null) {
  if (parts.length === 0) return
  if (state.owner !== owner) {
    stopSpeaking()
    sample = using
    publish({ ...SILENT, owner })
  }
  queue.push(...parts)
  if (!playing) void drain(client)
}

async function drain(client: QueryClient) {
  playing = true
  const mine = generation
  // The audio of the sentence after this one, fetched while this one plays.
  let ahead: { text: string; audio: Promise<Blob> } | null = null
  try {
    const speech = sample === null ? await client.ensureQueryData(speechQuery).catch(() => null) : null
    const provider = sample ?? speech?.providers.find(item => item.id === speech.speak) ?? null
    if (mine !== generation) return
    if (provider !== null) queue = queue.flatMap(part => within(part, provider.max_chars))
    while (mine === generation && queue.length > 0) {
      const text = queue.shift()!
      if (provider === null) {
        await systemVoice(text)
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
    if (mine === generation) publish(SILENT)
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

function systemVoice(text: string) {
  return new Promise<void>((resolve, reject) => {
    if (!('speechSynthesis' in window)) {
      return reject(new VoiceError('noVoiceInBrowser'))
    }
    const utterance = new SpeechSynthesisUtterance(text)
    utterance.lang = /[\u0600-\u06ff]/.test(text) ? 'ar' : 'en'
    halt = () => { window.speechSynthesis.cancel(); resolve() }
    utterance.onend = () => resolve()
    utterance.onerror = event => event.error === 'canceled' || event.error === 'interrupted'
      ? resolve()
      : reject(new VoiceError('noVoiceForLanguage'))
    window.speechSynthesis.speak(utterance)
  })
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
