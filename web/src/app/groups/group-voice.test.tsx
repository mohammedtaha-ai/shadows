// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it, vi } from 'vitest'
import { answers } from '@/test/fake-daemon'
import { localProvider, speechOf } from '@/test/speech-fixtures'
import { startApp, typeInto, until, type TestApp } from '@/test/test-app'

vi.mock('../voice/microphone', () => ({
  Microphone: { open: async () => ({ level: () => 0, record() {}, discard() {}, close() {}, finish: async () => new Blob(['sound']) }) },
}))
vi.mock('@/api/speech', async original => ({
  ...await original<typeof import('@/api/speech')>(), transcribe: async () => 'the release',
}))

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined })

it('a group takes dictation into the box alone, and says why it has no talk', async () => {
  const group = { id: 'g1', name: 'Team', needs_you: false, created_at: 'now', members: [{ slug: 'alpha', name: 'Alpha', thread_id: 'hidden1' }] }
  const a = app = await startApp('/aylul/groups/g1', {
    ...answers(),
    'GET /api/aylul/agents': { project_id: 'p1', agents: [{ slug: 'alpha', name: 'Alpha' }] },
    'GET /api/groups': [group], 'GET /api/groups/g1': group, 'GET /api/groups/g1/messages': [],
    'GET /api/threads/hidden1/operations': [], 'GET /api/aylul/permissions': [],
    'GET /api/speech': speechOf(localProvider),
  })
  const press = (name: string) => act(async () => a.button(name)!.click())
  await until(() => a.button('Dictate on this device') !== undefined)
  const box = a.container.querySelector('textarea')!
  typeInto(box, 'Plan')
  await press('Dictate on this device')
  await until(() => a.button('Stop dictating') !== undefined)
  expect(a.button('Stop and send')).toBeUndefined()
  await press('Stop dictating')
  await until(() => box.value === 'Plan the release')
  expect(a.calls.filter(call => call.startsWith('POST '))).toEqual([])
  await press('Why there is no talk in groups')
  await until(() => a.text().includes('several agents answer it'))
})
