// One job: reading replies aloud with the voices installed on this device.

import { useEffect, useRef, useSyncExternalStore } from 'react'
import type { ThreadEntry } from '@/api/threads'
import { withoutCode } from '@/app/voice'
import { storedFlag } from '../stored-flag'

/** Off until the person asks: a page that starts talking is a surprise. */
const readAloud = storedFlag('shadows.read-replies', false)

function subscribeToVoices(listener: () => void) {
  const speech = window.speechSynthesis
  speech?.addEventListener?.('voiceschanged', listener)
  return () => speech?.removeEventListener?.('voiceschanged', listener)
}

/** A remote voice would send the reply to its maker, so only local ones count. */
function localVoice(language: string): SpeechSynthesisVoice | undefined {
  return window.speechSynthesis?.getVoices().find(voice => voice.localService && voice.lang.toLowerCase().startsWith(language))
}

function hasLocalVoice(): boolean {
  return localVoice('') !== undefined
}

export function useReadAloud(): { available: boolean; on: boolean; toggle: () => void } {
  const on = readAloud.useValue()
  const available = useSyncExternalStore(subscribeToVoices, hasLocalVoice)
  return {
    available,
    on,
    toggle: () => {
      if (on) window.speechSynthesis.cancel()
      readAloud.set(!on)
    },
  }
}

/** The words of a reply without its markdown; code is seen, not heard. */
export function spokenText(markdown: string): string[] {
  return withoutCode(markdown)
    .replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/^\s*(#{1,6}|>|[-*+]|\d+\.)\s+/gm, '')
    .replace(/^\s*\|?[\s:|-]+\|?\s*$/gm, '')
    .replace(/[`*_~|]+/g, ' ')
    .split(/\n+/)
    .map(line => line.replace(/\s+/g, ' ').trim())
    .filter(line => line !== '')
}

/** Most of the letters decide: an Arabic reply still names files in Latin. */
export function languageOf(text: string): 'ar' | 'en' {
  const arabic = text.match(/[\u0600-\u06ff]/g)?.length ?? 0
  const latin = text.match(/[a-z]/gi)?.length ?? 0
  return arabic > latin ? 'ar' : 'en'
}

/** Reads each reply that lands while the conversation is open, once its turn has
 * ended. Answers true when reading is on and this device has no voice for the
 * last reply. */
export function useSpokenReplies(entries: readonly ThreadEntry[] | undefined, running: boolean, talking = false): boolean {
  const on = readAloud.useValue()
  const read = useRef<number | null>(null)
  const latest = entries?.findLast(entry => entry.kind === 'AgentMessage')
  const [ordinal, body] = [latest?.ordinal ?? -1, latest?.body ?? '']
  const loaded = entries !== undefined
  const language = languageOf(body)
  const voiceless = useSyncExternalStore(subscribeToVoices, () => localVoice(language) === undefined)
  useEffect(() => {
    if (!loaded) return
    // What was here when the conversation opened has been read by eye.
    if (read.current === null) {
      read.current = ordinal
      return
    }
    if (running || ordinal <= read.current) return
    read.current = ordinal
    // Talk already reads this turn sentence by sentence. Do not replay it when Talk ends.
    if (!on || talking) return
    const voice = localVoice(language)
    if (voice === undefined) return
    window.speechSynthesis.cancel()
    for (const line of spokenText(body)) {
      const utterance = new SpeechSynthesisUtterance(line)
      utterance.voice = voice
      utterance.lang = voice.lang
      window.speechSynthesis.speak(utterance)
    }
  }, [loaded, running, ordinal, body, language, on, talking])
  useEffect(() => () => window.speechSynthesis?.cancel(), [])
  return on && !talking && body !== '' && voiceless
}
