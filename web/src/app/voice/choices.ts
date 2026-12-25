// One job: what the person chose about their voice, kept in this browser: its microphone and voices are this device's.
import { useSyncExternalStore } from 'react'
import type { Locale } from '@/i18n'

export interface VoiceChoices {
  /** Seconds of quiet that end what the person is saying in a talk; 0 leaves that to their press. */
  readonly pause: number
  /** Dictation is written down by this device wherever it can. */
  readonly dictateHere: boolean
  /** Each reply is read aloud when it lands. */
  readonly readReplies: boolean
  /** Whom outside this device the person has agreed to be heard or read by. */
  readonly agreed: readonly string[]
}

export const PAUSES = [2, 3, 5, 8, 0] as const

/** A pause in words: Arabic counts two, three to ten and more in forms of their own. */
export const pauseInWords = (seconds: number, locale: Locale): string =>
  new Intl.NumberFormat(`${locale}-u-nu-latn`, { style: 'unit', unit: 'second', unitDisplay: 'long' }).format(seconds)

const KEY = 'shadows.voice'
/** Three seconds is a guess on the careful side, not a measured number: too short sends half a
 * thought, too long costs a wait that Send now ends. */
const FIRST: VoiceChoices = { pause: 3, dictateHere: true, readReplies: false, agreed: [] }

const listeners = new Set<() => void>()
/** The record last read, and what it says; without storage, what this page was told. */
let known: { record: string | null; choices: VoiceChoices } | null = null

function read(record: string | null): Partial<VoiceChoices> {
  // Where reading replies was kept before the other choices joined it.
  if (record === null) return { readReplies: window.localStorage.getItem('shadows.read-replies') === 'on' }
  const saved: unknown = JSON.parse(record)
  if (typeof saved !== 'object' || saved === null) return {}
  const { pause, dictateHere, readReplies, agreed } = saved as Record<string, unknown>
  return {
    ...(PAUSES.some(known => known === pause) && { pause: pause as number }),
    ...(typeof dictateHere === 'boolean' && { dictateHere }),
    ...(typeof readReplies === 'boolean' && { readReplies }),
    ...(Array.isArray(agreed) && { agreed: agreed.filter(item => typeof item === 'string') }),
  }
}

const stored = () => {
  try { return window.localStorage.getItem(KEY) } catch { return null }
}

function voiceChoices(): VoiceChoices {
  const record = stored()
  if (known?.record !== record) {
    known = { record, choices: FIRST }
    try {
      known.choices = { ...FIRST, ...read(record) }
    } catch {
      // Nothing readable was kept.
    }
  }
  return known.choices
}

function tell() {
  for (const listener of listeners) listener()
}

/** Another window's change holds here too. */
function onStorage(event: StorageEvent) {
  if (event.key === KEY || event.key === null) tell()
}

function subscribe(listener: () => void) {
  if (listeners.size === 0) window.addEventListener('storage', onStorage)
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
    if (listeners.size === 0) window.removeEventListener('storage', onStorage)
  }
}

export const useVoiceChoices = (): VoiceChoices => useSyncExternalStore(subscribe, voiceChoices)

export function chooseVoice(change: Partial<VoiceChoices>): void {
  const choices = { ...voiceChoices(), ...change }
  try {
    window.localStorage.setItem(KEY, JSON.stringify(choices))
  } catch {
    // This page keeps it.
  }
  known = { record: stored(), choices }
  tell()
}
