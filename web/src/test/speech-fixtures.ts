// One job: speech providers as Core answers them, for tests of the voice.
import type { Speech, SpeechProvider } from '@/api/speech'

export const localProvider: SpeechProvider = {
  id: 'local', label: 'Local server', base_url: 'http://127.0.0.1:8000/v1', key_set: false, needs_key: false, ready: true, saved: true,
  language: 'auto', max_chars: 1000, speed: 1, stt_model: 'whisper', tts_model: 'kokoro', voice: 'one',
}

export const groq: SpeechProvider = {
  ...localProvider, id: 'groq', label: 'Groq', base_url: 'https://api.groq.com/openai/v1', key_set: true, needs_key: true,
}

/** `listen` hears the person; `speak` reads replies, this device's own voice when it is `null`. */
export const speechOf = (listen: SpeechProvider | null, speak: SpeechProvider | null = null): Speech => ({
  providers: [...new Set([listen, speak])].filter(provider => provider !== null),
  listen: listen?.id, listen_wav: false, speak: speak?.id,
})
