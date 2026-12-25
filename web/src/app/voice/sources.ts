// One job: who hears the person now, for dictation and for a talk, and who reads the replies.
import { useQuery } from '@tanstack/react-query'
import { useMemo } from 'react'
import { type SpeechProvider, speechQuery } from '@/api/speech'
import { useVoiceChoices } from './choices'
import { deviceSource, useDeviceLanguage } from './device-source'
import { outside, placeKey, providerSource } from './provider-source'
import type { Source } from './take'

/** Whom a talk goes to. It records by itself, so it needs a provider: this device's own
 * recognition holds the microphone and tells no loudness, which is how a talk hears a pause. */
export interface TalkPlaces {
  readonly hears: SpeechProvider
  readonly wav: boolean
  /** Who reads the replies; `null` for this device's own voices. */
  readonly reads: SpeechProvider | null
}

export interface VoicePlaces {
  /** `reading` until it is known where a voice would go: nothing is recorded before that. */
  readonly state: 'reading' | 'unread' | 'read'
  /** Why it could not be read, with `again` to try. */
  readonly error: Error | null
  readonly again: () => void
  /** `null`: nothing can write speech down yet. */
  readonly dictation: Source | null
  readonly talk: TalkPlaces | null
  /** The provider that could take dictation where this device can too, so the person has a choice. */
  readonly either: SpeechProvider | null
}

export function useVoicePlaces(): VoicePlaces {
  const speech = useQuery(speechQuery)
  const language = useDeviceLanguage()
  const { dictateHere } = useVoiceChoices()
  const { data, error, refetch } = speech
  return useMemo(() => {
    const hears = data?.providers.find(item => item.id === data.listen) ?? null
    const reads = data?.providers.find(item => item.id === data.speak) ?? null
    const wav = data?.listen_wav ?? false
    const device = language ? deviceSource(language) : null
    // Without Core this device can still write words down.
    const known = language !== undefined && (data !== undefined || (error !== null && device !== null))
    return {
      state: known ? 'read' : data === undefined && error !== null ? 'unread' : 'reading',
      error: data === undefined ? error : null,
      again: () => void refetch(),
      dictation: !known ? null : device !== null && (dictateHere || hears === null) ? device
        : hears === null ? null : providerSource(hears, wav),
      talk: hears === null ? null : { hears, wav, reads },
      either: device === null ? null : hears,
    }
  }, [data, error, refetch, language, dictateHere])
}

/** Whoever outside this device a voice or a reply goes to, with the key the person's agreement is kept under. */
export function outsideNames(place: Source | TalkPlaces): { key: string; name: string }[] {
  const all = 'open' in place ? [{ key: `hears ${place.key}`, name: place.outside }] : [
    { key: `hears ${placeKey(place.hears)}`, name: outside(place.hears) },
    ...(place.reads === null ? [] : [{ key: `reads ${placeKey(place.reads)}`, name: outside(place.reads) }]),
  ]
  return all.flatMap(({ key, name }) => name === null ? [] : [{ key, name }])
}
