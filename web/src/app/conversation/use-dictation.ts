// One job: taking down speech as text, on this device only.
//
// Browsers may send recognition to a remote service. This asks for on-device
// recognition alone, and offers nothing where the browser has none ready: no
// audio leaves the machine and no language pack is downloaded.

import { useEffect, useRef, useState } from 'react'
import type { Locale } from '@/i18n'

interface Recognition extends EventTarget {
  lang: string
  continuous: boolean
  interimResults: boolean
  processLocally: boolean
  start(): void
  stop(): void
  abort(): void
}

interface RecognitionClass {
  new (): Recognition
  available?: (options: { langs: string[]; processLocally: boolean }) => Promise<string>
}

interface RecognitionResults extends Event {
  readonly resultIndex: number
  readonly results: ArrayLike<ArrayLike<{ readonly transcript: string }> & { readonly isFinal: boolean }>
}

function recognitionClass(): RecognitionClass | undefined {
  const page = window as unknown as Record<string, RecognitionClass | undefined>
  return page.SpeechRecognition ?? page.webkitSpeechRecognition
}

/** The person's own variant of the interface's language, when the browser names one. */
function spokenLanguage(locale: Locale): string {
  return navigator.languages.find(language => language.startsWith(`${locale}-`)) ?? (locale === 'ar' ? 'ar-SA' : 'en-US')
}

export interface Dictation {
  /** This device can take down the interface's language now. */
  available: boolean
  listening: boolean
  /** Why the last try stopped: the microphone was refused, or it failed. */
  problem: 'refused' | 'failed' | null
  toggle: () => void
}

/** `onText` gets each finished phrase; nothing is ever sent by speaking. */
export function useDictation(locale: Locale, onText: (text: string) => void): Dictation {
  const [language, setLanguage] = useState<string | null>(null)
  const [listening, setListening] = useState(false)
  const [problem, setProblem] = useState<Dictation['problem']>(null)
  const current = useRef<Recognition | null>(null)
  const heard = useRef(onText)
  useEffect(() => { heard.current = onText })

  useEffect(() => {
    let left = false
    const wanted = spokenLanguage(locale)
    recognitionClass()?.available?.({ langs: [wanted], processLocally: true }).then(
      (answer) => { if (!left) setLanguage(answer === 'available' ? wanted : null) },
      () => { if (!left) setLanguage(null) },
    )
    return () => {
      left = true
      current.current?.abort()
    }
  }, [locale])

  const toggle = () => {
    if (current.current !== null) return current.current.stop()
    const Recogniser = recognitionClass()
    if (Recogniser === undefined || language === null) return
    const recognition = new Recogniser()
    recognition.lang = language
    recognition.processLocally = true
    recognition.continuous = true
    recognition.interimResults = false
    recognition.addEventListener('result', (event) => {
      const { resultIndex, results } = event as RecognitionResults
      for (let i = resultIndex; i < results.length; i++) {
        const text = results[i]!.isFinal ? results[i]![0]?.transcript.trim() : undefined
        if (text) heard.current(text)
      }
    })
    recognition.addEventListener('error', (event) => {
      const { error } = event as Event & { error?: string }
      // Silence and our own stop are not failures.
      if (error === 'no-speech' || error === 'aborted') return
      setProblem(error === 'not-allowed' ? 'refused' : 'failed')
    })
    recognition.addEventListener('end', () => {
      current.current = null
      setListening(false)
    })
    current.current = recognition
    setProblem(null)
    try {
      recognition.start()
      setListening(true)
    } catch {
      current.current = null
      setProblem('failed')
    }
  }

  return { available: language !== null, listening, problem, toggle }
}
