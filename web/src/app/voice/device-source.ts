// One job: speech written down by the browser itself, on this device only.
//
// Browsers may send recognition to a remote service. This asks for on-device recognition alone, and is
// there only where the browser has it ready: no audio leaves the machine and no language is downloaded.

import { useEffect, useState } from 'react'
import { type Locale, useLocale } from '@/i18n'
import type { Source } from './take'
import { VoiceError, type VoiceProblem } from './voice-error'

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

/** The language this device can write down now, the interface's own; `null` when it cannot,
 * `undefined` until the browser has said. */
export function useDeviceLanguage(): string | null | undefined {
  const { locale } = useLocale()
  const [answer, setAnswer] = useState<{ locale: Locale; language: string | null } | null>(null)
  const asks = recognitionClass()?.available !== undefined
  useEffect(() => {
    let left = false
    const say = (language: string | null) => { if (!left) setAnswer({ locale, language }) }
    const wanted = spokenLanguage(locale)
    recognitionClass()?.available?.({ langs: [wanted], processLocally: true })
      .then(state => say(state === 'available' ? wanted : null), () => say(null))
    // A browser that never says must not hold the microphone back.
    const enough = setTimeout(() => say(null), 2000)
    return () => { left = true; clearTimeout(enough) }
  }, [locale])
  return !asks ? null : answer?.locale === locale ? answer.language : undefined
}

const PROBLEMS: Record<string, VoiceProblem> = {
  'not-allowed': 'microphoneBlocked', 'service-not-allowed': 'microphoneBlocked', 'audio-capture': 'noMicrophone',
}

export function deviceSource(language: string): Source {
  return {
    key: 'device',
    outside: null,
    keepsSound: false,
    async open({ onWords, onStopped }) {
      const recognition = new (recognitionClass()!)()
      recognition.lang = language
      recognition.processLocally = true
      recognition.continuous = true
      recognition.interimResults = false
      let state: 'hearing' | 'finishing' | 'closed' = 'hearing'
      let problem: VoiceProblem = 'dictationStopped'
      const rest: string[] = []
      recognition.addEventListener('result', event => {
        const { resultIndex, results } = event as RecognitionResults
        for (let i = resultIndex; i < results.length; i++) {
          const words = results[i]!.isFinal ? results[i]![0]?.transcript.trim() : undefined
          if (!words || state === 'closed') continue
          if (state === 'finishing') rest.push(words)
          else onWords(words)
        }
      })
      recognition.addEventListener('error', event => {
        problem = PROBLEMS[(event as Event & { error?: string }).error ?? ''] ?? 'dictationStopped'
      })
      const ended = new Promise<void>(resolve => {
        recognition.addEventListener('end', () => {
          resolve()
          // Browsers end it after a long quiet too: a person who goes on speaking must be told.
          if (state === 'hearing') onStopped(new VoiceError(problem))
        })
      })
      try {
        recognition.start()
      } catch (cause) {
        throw new VoiceError('dictationStopped', { cause })
      }
      return {
        level: () => 0,
        async finish() {
          if (state === 'hearing') { state = 'finishing'; recognition.stop() }
          await ended
          return rest.join(' ')
        },
        close() {
          state = 'closed'
          recognition.abort()
        },
      }
    },
  }
}
