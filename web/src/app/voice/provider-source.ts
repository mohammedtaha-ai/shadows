// One job: speech written down by the chosen provider, from one recording, and where that provider is.
import type { SpeechProvider } from '@/api/speech'
import { Microphone } from './microphone'
import type { Source } from './take'
import { VoiceError } from './voice-error'
import { writeDown } from './write-down'

/** Whom outside this device `provider` is, by name. A server the person runs is here only while
 * its address is this machine's own; Core, which calls it, always is. */
export function outside(provider: SpeechProvider): string | null {
  if (provider.id !== 'local') return provider.label
  try {
    const { hostname, host } = new URL(provider.base_url)
    return ['localhost', '127.0.0.1', '[::1]'].includes(hostname) ? null : host
  } catch {
    return provider.label
  }
}

/** The name of `provider` among the places agreed to: another address is another place. */
export const placeKey = (provider: SpeechProvider): string => provider.id === 'local' ? `local ${provider.base_url}` : provider.id

/** `wav`: the provider takes no other sound. */
export function providerSource(provider: SpeechProvider, wav: boolean): Source {
  return {
    key: placeKey(provider),
    outside: outside(provider),
    keepsSound: true,
    async open({ onStopped }) {
      const microphone = await Microphone.open(() => onStopped(new VoiceError('microphoneLost')))
      microphone.record()
      let recording: Promise<Blob> | null = null
      return {
        level: () => microphone.level(),
        async finish(signal) {
          recording ??= microphone.finish(wav).finally(() => microphone.close())
          return writeDown(await recording, signal)
        },
        close: () => microphone.close(),
      }
    },
  }
}
