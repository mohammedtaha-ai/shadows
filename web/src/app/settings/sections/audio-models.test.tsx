// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { SpeechProvider } from '@/api/speech'
import { answers } from '@/test/fake-daemon'
import { startApp, until, type TestApp } from '@/test/test-app'

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null })

it('says a picked model is in use only after it is saved', async () => {
  let provider: SpeechProvider = {
    id: 'openai', label: 'OpenAI', base_url: 'https://api.openai.com/v1', key_set: true, needs_key: true,
    ready: true, saved: true, language: 'auto', max_chars: 4096, speed: 1,
    stt_model: 'gpt-4o-transcribe', tts_model: 'tts-1', voice: 'alloy',
  }
  const speech = () => Response.json({
    providers: [provider], listen: 'openai', listen_wav: false, speak: 'openai',
    live: { label: 'Gemini', voice: 'Kore', voices: [], key_set: false, keys: [] },
  })
  app = await startApp('/projects/p1/new?settings=voice', { ...answers(),
    'GET /api/speech': speech,
    'GET /api/speech/providers/openai/models': { models: ['tts-1', 'tts-1-hd'].map(id =>
      ({ id, kind: 'synthesis', rate: null, reference: false, selectable: true })) },
    'PUT /api/speech/providers/openai': () => { provider = { ...provider, tts_model: 'tts-1-hd' }; return speech() },
  })
  const row = (id: string) => [...document.querySelectorAll('section[aria-label="Audio models"] li')]
    .find(one => one.querySelector('bdi')?.textContent === id)
  const card = () => [...document.querySelectorAll<HTMLButtonElement>('ul[aria-label="Speech providers"] button[aria-expanded]')][0]
  await until(() => card() !== undefined)
  act(() => card().click())
  await until(() => row('tts-1-hd') !== undefined)
  expect(row('tts-1')!.textContent).toContain('Selected')

  act(() => row('tts-1-hd')!.querySelector('button')!.click())
  expect(row('tts-1-hd')!.textContent).toContain('Save to use it')
  // happy-dom finds the speed slider's 0.1 steps invalid and would block a plain submit.
  act(() => { row('tts-1-hd')!.closest('form')!.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })) })
  await until(() => row('tts-1-hd')?.textContent?.includes('Selected') === true)
})
