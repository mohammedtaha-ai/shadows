// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { answers } from '@/test/fake-daemon'
import { type Answer, type TestApp, startApp, until } from '@/test/test-app'

let open: TestApp | null = null
afterEach(() => { open?.unmount(); open = null })

const project = (id: string, name: string, assistant = false) => ({
  id, name, slug: name.toLowerCase(), directory: `/work/${id}`, assistant, created_at: '2026-12-01T00:00:00Z',
})
const page = (over: Record<string, Answer>) => startApp('/aylul?settings=agents&agent=aylul', { ...answers(),
  'GET /api/projects': [project('p1', 'Clinic'), project('p2', 'Bakery'), project('home', 'AYLUL', true)],
  'GET /api/aylul/providers': [{ slug: 'fixture-provider', name: 'Fixture', base_url: 'https://example.com',
    models: [{ id: 'fake-large', context_window: 200000 }], key_set: false, created_at: 'now', updated_at: 'now' }],
  'GET /api/aylul/agents': { project_id: 'home', agents: [{ slug: 'aylul', name: 'AYLUL',
    provider: 'fixture-provider', default_model: 'fake-large', deleted: false, created_at: 'now', updated_at: 'now' }] },
  'GET /api/aylul/agents/aylul/told': { instructions: 'Your name is AYLUL.', added: null },
  'GET /api/aylul/agents/aylul/memory': { home: '/home/aylul', keeping: 'here', notes: [], unread: [] },
  ...over })
const lets = (name: string) => document.querySelector<HTMLInputElement>(`input[aria-label="Let it read ${name}"]`)

it('every project is off until it is switched on, and the provider is named first', async () => {
  let chosen = { project_ids: [] as string[], revision: 0 }
  const app = (open = await page({
    'GET /api/aylul/agents/aylul/projects': () => Response.json(chosen),
    'PUT /api/aylul/agents/aylul/projects': async (request: Request) => {
      const { project_ids } = await request.json() as { project_ids: string[] }
      chosen = { project_ids, revision: chosen.revision + 1 }
      return Response.json(chosen)
    },
  }))
  await until(() => lets('Clinic')?.disabled === false)
  expect([lets('Clinic')?.checked, lets('Bakery')?.checked, lets('AYLUL')]).toEqual([false, false, null])
  expect(app.text()).toContain('go to Fixture')
  act(() => lets('Clinic')?.click())
  await until(() => lets('Clinic')?.checked === true && lets('Clinic')?.disabled === false)
  expect(lets('Bakery')?.checked).toBe(false)
  act(() => lets('Clinic')?.click())
  await until(() => lets('Clinic')?.checked === false && lets('Clinic')?.disabled === false)
  const asked = app.bodies as { expected_revision: number; project_ids: string[] }[]
  expect(asked.map(body => [body.expected_revision, body.project_ids])).toEqual([[0, ['p1']], [1, []]])
})

it('a choice made in another window is shown and never written over', async () => {
  let chosen = { project_ids: [] as string[], revision: 0 }
  const app = (open = await page({
    'GET /api/aylul/agents/aylul/projects': () => Response.json(chosen),
    'PUT /api/aylul/agents/aylul/projects': () => {
      chosen = { project_ids: ['p2'], revision: 3 }
      return Response.json({ code: 'REVISION_CONFLICT', message: 'stale', current_revision: 3 }, { status: 409 })
    },
  }))
  await until(() => lets('Clinic')?.disabled === false)
  act(() => lets('Clinic')?.click())
  await until(() => lets('Bakery')?.checked === true)
  expect(lets('Clinic')?.checked).toBe(false)
  expect(app.text()).toContain('changed in another window')
})

it('a choice that cannot be read says so and shows no switch', async () => {
  const app = (open = await page({
    'GET /api/aylul/agents/aylul/projects': () => Response.json(
      { code: 'STORAGE_UNAVAILABLE', message: 'storage is unavailable' }, { status: 400 }),
  }))
  await until(() => app.text().includes('storage is unavailable'))
  expect(lets('Clinic')).toBeNull()
})
