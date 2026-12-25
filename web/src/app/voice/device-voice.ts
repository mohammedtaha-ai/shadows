// One job: the voices installed on this device, one for each language.
import { useSyncExternalStore } from 'react'
import type { SpokenLanguage } from './by-language'
import { VoiceError } from './voice-error'

/** Browsers read the list late and say so once; one that never does has no voices. */
const LIST_MS = 1000

/** A remote voice would send the text to its maker, so only the ones on this device count. */
const voicesHere = () => window.speechSynthesis?.getVoices().filter(voice => voice.localService) ?? []

function subscribe(listener: () => void) {
  const speech = window.speechSynthesis
  speech?.addEventListener?.('voiceschanged', listener)
  return () => speech?.removeEventListener?.('voiceschanged', listener)
}

export const useHasDeviceVoice = (): boolean => useSyncExternalStore(subscribe, () => voicesHere().length > 0)

export function voiceFor(language: SpokenLanguage): SpeechSynthesisVoice | undefined {
  const speaks = voicesHere().filter(voice => new RegExp(`^${language}([-_]|$)`, 'i').test(voice.lang))
  return speaks.find(voice => voice.default) ?? speaks.find(voice => navigator.languages.includes(voice.lang)) ?? speaks[0]
}

/** Resolves once this device has a voice to speak with, else rejects. */
export function deviceVoices(): Promise<void> {
  return new Promise((resolve, reject) => {
    if (voicesHere().length > 0) return resolve()
    const look = () => {
      leave()
      clearTimeout(enough)
      if (voicesHere().length > 0) resolve()
      else reject(new VoiceError('noVoiceInBrowser'))
    }
    const leave = subscribe(look)
    const enough = setTimeout(look, 'speechSynthesis' in window ? LIST_MS : 0)
  })
}

/** Says `text`. `halted` is given what cuts it short, which counts as said. */
export function utter(text: string, voice: SpeechSynthesisVoice, halted: (halt: () => void) => void): Promise<void> {
  return new Promise((resolve, reject) => {
    const utterance = new SpeechSynthesisUtterance(text)
    utterance.voice = voice
    utterance.lang = voice.lang
    halted(() => { window.speechSynthesis.cancel(); resolve() })
    utterance.onend = () => resolve()
    utterance.onerror = event => event.error === 'canceled' || event.error === 'interrupted'
      ? resolve()
      : reject(new VoiceError('replyNotRead', { cause: event.error }))
    window.speechSynthesis.speak(utterance)
  })
}
