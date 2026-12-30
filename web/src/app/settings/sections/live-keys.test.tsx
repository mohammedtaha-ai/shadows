// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { LiveKey } from '@/api/speech'
import { answers } from '@/test/fake-daemon'
import { startApp, typeInto, until, type TestApp } from '@/test/test-app'

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null })

const speech = (keys: LiveKey[]) => ({
  providers: [], listen: null, listen_wav: false, speak: null,
  live: { label: 'Gemini', voice: 'Kore', voices: [{ id: 'Kore', description: 'Firm' }], key_set: keys.length > 0, keys },
})

it('shows each key with its state, moves one, and adds one that is tested at once', async () => {
  let keys: LiveKey[] = [
    { id: 'a', name: 'Free', state: 'limited', limited_until: '2026-07-02T07:00:00.000000000Z' },
    { id: 'b', name: 'Paid', state: 'works', limited_until: null },
  ]
  app = await startApp('/projects/p1/new?settings=voice', { ...answers(),
    'GET /api/speech': () => Response.json(speech(keys)),
    'GET /api/speech/live/models': { models: [] },
    'PUT /api/speech/live/key-order': () => { keys = keys.toReversed(); return Response.json(speech(keys)) },
    'POST /api/speech/live/keys': () => {
      keys = [...keys, { id: 'c', name: 'Third', state: 'untried', limited_until: null }]
      return Response.json(speech(keys))
    },
    'POST /api/speech/live/keys/c/test': () => {
      keys = keys.map(key => key.id === 'c' ? { ...key, state: 'refused' } : key)
      return Response.json({ ok: false, message: 'Gemini refused the key “Third”.' })
    },
  })
  const rows = () => [...document.querySelectorAll('ol[aria-label^="Keys"] > li')].map(row => row.textContent!)
  await until(() => rows().length === 2)
  expect(rows()[0]).toMatch(/^FreeLimit reached until .*:\d\d/)
  expect(rows()[1]).toMatch(/^PaidWorks/)

  act(() => app!.button('Try Paid earlier')!.click())
  await until(() => rows()[0].startsWith('Paid'))

  const field = (label: string) => [...document.querySelectorAll('label')].find(one => one.textContent!.startsWith(label))!.querySelector('input')!
  act(() => { typeInto(field('Name'), 'Third'); typeInto(field('Gemini API key'), 'k-third') })
  act(() => app!.button('Add key')!.click())
  await until(() => rows()[2]?.includes('Refused') === true)
  expect(rows()[2]).toContain('Gemini refused the key “Third”.')
  expect(field('Gemini API key').value).toBe('')
})

it('loads rates only after saving a live key and hides them after its removal', async () => {
  let keys: LiveKey[] = []
  const models = 'GET /api/speech/live/models'
  app = await startApp('/projects/p1/new?settings=voice', { ...answers(),
    'GET /api/speech': () => Response.json(speech(keys)),
    'POST /api/speech/live/keys': () => {
      keys = [{ id: 'first', name: 'Work', state: 'works', limited_until: null }]
      return Response.json(speech(keys))
    },
    'POST /api/speech/live/keys/first/test': { ok: true, message: 'OK' },
    'DELETE /api/speech/live/keys/first': () => {
      keys = []
      return new Response(null, { status: 204 })
    },
    [models]: { call_model: 'example-live', models: [
      { id: 'example-live', kind: 'live', rate: { unit: 'minute', usd: 0.0045 } },
      { id: 'example-tts', kind: 'synthesis', rate: null },
    ] },
  })
  await until(() => app!.button('Add key') !== undefined)
  const field = (label: string) => [...document.querySelectorAll('label')].find(one => one.textContent!.startsWith(label))!.querySelector('input')!
  act(() => { typeInto(field('Name'), 'Work'); typeInto(field('Gemini API key'), 'test-only') })
  expect(app.calls).not.toContain(models)
  expect(app.text()).not.toContain('Audio models')
  act(() => app!.button('Add key')!.click())
  await until(() => app!.text().includes('example-tts'))
  expect(app.urls).toContain(models + '?key_id=first')
  expect(app.text()).toContain('$0.0045 / minute')
  expect(app.text()).toContain('Price unavailable')
  act(() => app!.button('Edit')!.click())
  act(() => app!.button('Remove key')!.click())
  await until(() => !app!.text().includes('Audio models'))
  expect(app.text()).not.toContain('example-live')
})
