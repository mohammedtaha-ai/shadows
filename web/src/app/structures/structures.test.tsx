// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { answers } from '@/test/fake-daemon'
import { layoutStructure } from './layout'
import { type TestApp, startApp, typeInto, until } from '@/test/test-app'

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null })

const content = { parts: [{ name: 'app', owns: 'All.', presence: 'required', holds: ['table'], layerless: false, layers: [
  { id: 'screens', role: 'Shows', required: true, may_use: [{ part_kind: null, layer: 'logic' }] },
  { id: 'logic', role: 'Decides', required: true, may_use: [] },
] }], rules: [{ id: 'P1', text: 'قاعدة', parts: ['app'] }] }
const mine = { id: 's1', name: 'Mine', about: '', shipped: false, number: 1, content, versions: [{ number: 1, note: 'first', created_at: '2026-12-24T00:00:00Z' }] }

it('saves the edited structure as shown, and keeps the edits when the save is refused', async () => {
  const a = app = await startApp('/extensions/structures/s1', {
    ...answers(),
    'GET /api/structures/s1': mine,
    'POST /api/structures/s1/versions': () => Response.json({ code: 'INVALID_COMMAND', message: 'Version 2 already exists.' }, { status: 409 }),
  })
  await until(() => a.button('Edit') !== undefined)
  act(() => a.button('Edit')!.click())
  const names = () => [...a.container.querySelectorAll<HTMLInputElement>('[aria-label="Layer name"]')]
  // Renaming a used layer keeps the arrow to it.
  typeInto(names()[1]!, 'rules')
  act(() => a.button('Save as version 2')!.click())
  await until(() => a.text().includes('Version 2 already exists.'))
  expect(a.bodies.at(-1)).toMatchObject({ expected_latest: 1, content: { rules: [{ id: 'P1', text: 'قاعدة', parts: ['app'] }], parts: [{ holds: ['table'], layers: [
    { id: 'screens', may_use: [{ part_kind: null, layer: 'rules' }] }, { id: 'rules', may_use: [] }] }] } })
  expect(names()[1]!.value).toBe('rules')
})

it('leads an arrow that skips a layer down the side, where the layer between does not hide it', () => {
  const layer = (id: string, ...uses: string[]) => ({ id, role: id, required: true, may_use: uses.map(layer => ({ layer, part_kind: null })) })
  const { arrows } = layoutStructure({ rules: [], parts: [{ name: 'service', owns: '', presence: 'required', holds: [], layerless: false,
    layers: [layer('core'), layer('store', 'core'), layer('http', 'core', 'store')] }] })
  expect(arrows.filter(arrow => arrow.lane !== undefined).map(arrow => `${arrow.from}>${arrow.to}`)).toEqual(['service/http>service/core'])
})
