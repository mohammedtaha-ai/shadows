// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { answers } from '@/test/fake-daemon'
import { type TestApp, startApp, until } from '@/test/test-app'

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null })

const view = {
  state: 'choice', why: null, size: { files: 20, code_files: 20, bytes: 1000, languages: [{ language: 'php', files: 20 }] },
  area_count: 0, estimated_tokens: 100_000, reader: null, areas: [], thread_id: null, choice: null, left: null,
  report: { what_it_is: 'A blog.', how_it_is_divided: 'By folders.', good: [], wrong: [], written_at: '2026-12-25T00:00:00Z',
    fits: { structure: 'laravel', why: 'It is Laravel.' },
    candidates: [{ structure: 'laravel', name: 'Laravel', number: 1, places: [], violations: 0, examples: [], placed: 10, files: 20, outside: [] }] },
}

it('sends the recommended structure with a choice that orders, and none with keep', async () => {
  const a = app = await startApp('/projects/p1/intake', {
    ...answers(),
    'GET /api/projects/p1/intake': () => Response.json(view),
    'POST /api/projects/p1/intake/choice': () => Response.json({ choice: 'new_only', structure: 'Laravel', next: '' }),
  })
  await until(() => a.button('Choose: order for new work') !== undefined)
  act(() => a.button('Choose: order for new work')!.click())
  await until(() => a.bodies.length === 1)
  expect(a.bodies[0]).toMatchObject({ choice: 'new_only', structure: 'laravel' })
  await until(() => !a.button('Choose: keep it as it is')!.disabled)
  act(() => a.button('Choose: keep it as it is')!.click())
  await until(() => a.bodies.length === 2)
  expect(a.bodies[1]).toMatchObject({ choice: 'keep' })
  expect(a.bodies[1]).not.toHaveProperty('structure')
})
