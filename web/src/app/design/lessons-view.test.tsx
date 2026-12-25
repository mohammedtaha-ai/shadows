// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { Lesson } from '@/api/lessons'
import { answers } from '@/test/fake-daemon'
import { type Answer, type TestApp, dialogButton, startApp, typeInto, until } from '@/test/test-app'

let open: TestApp | null = null
afterEach(() => { open?.unmount(); open = null })

const lesson = (over: Partial<Lesson> = {}): Lesson => ({
  task_id: 'task-1', workflow_id: 'w1', version: 2, plan_title: 'Orders', task: 3, task_title: 'Save an order',
  recorded_at: '2026-12-20T10:00:00Z', corrected: null, stopped_by: 'The table was missing.',
  plan_should_have_said: 'Name the migration.', missing: ['the table'], files: ['src/orders.rs'], files_changed: [], ...over,
})
const page = (over: Record<string, Answer>) => startApp('/projects/p1/workspace?view=decisions',
  { ...answers(), 'GET /api/projects/p1/decisions': [], ...over })
const press = (app: TestApp, name: string) => act(() => app.button(name)?.click())
const area = () => document.querySelector<HTMLTextAreaElement>('textarea[aria-label="The lesson of Save an order, in your words"]')

it('a lesson is corrected, and then stands in the words of the person', async () => {
  let there = lesson()
  const app = (open = await page({
    'GET /api/projects/p1/lessons': () => Response.json([there]),
    'PUT /api/projects/p1/lessons/task-1': async (request: Request) => {
      const { words } = await request.json() as { words: string }
      there = lesson({ corrected: { words, said_at: '2026-12-25T10:00:00Z' } })
      return Response.json(there)
    },
  }))
  await until(() => app.text().includes('The table was missing.'))
  expect(app.text()).not.toContain('Your words')
  press(app, 'Correct the lesson of Save an order')
  expect(document.activeElement).toBe(area())
  expect(area()?.value).toBe('The table was missing.\n\nName the migration.')
  typeInto(area()!, 'Orders live in the archive now.')
  press(app, 'Save')
  await until(() => area() === null)
  expect(app.text()).toContain('Your words')
  expect(app.text()).toContain('Orders live in the archive now.')
  expect(app.bodies).toEqual([{ command_id: expect.any(String), words: 'Orders live in the archive now.' }])
  expect(document.activeElement).toBe(app.button('Correct the lesson of Save an order'))
})

it('removing asks once, says it is for good, and takes the lesson off the page', async () => {
  let there = [lesson()]
  const app = (open = await page({
    'GET /api/projects/p1/lessons': () => Response.json(there),
    'DELETE /api/projects/p1/lessons/task-1': () => { there = []; return new Response(null, { status: 204 }) },
  }))
  await until(() => app.button('Remove the lesson of Save an order') !== undefined)
  press(app, 'Remove the lesson of Save an order')
  await until(() => dialogButton('Remove') !== undefined)
  expect(app.text()).toContain('cannot be undone')
  expect(app.calls.filter(call => call.startsWith('DELETE'))).toEqual([])
  act(() => dialogButton('Remove')?.click())
  await until(() => app.text().includes('The lesson is removed.'))
  expect(app.button('Remove the lesson of Save an order')).toBeUndefined()
  expect(app.text()).toContain('No lesson yet')
})

it('what git did not say never reads as nothing changed', async () => {
  let there = lesson({ files_changed: null })
  const app = (open = await page({ 'GET /api/projects/p1/lessons': () => Response.json([there]) }))
  await until(() => app.text().includes('Git did not say'))
  expect(app.text()).not.toContain('None of its files has changed')
  const stream = app.sources.find(source => source.url.includes('/projects/p1/events'))!
  act(() => stream.caughtUp(0))
  await until(() => app.queryClient.isFetching() === 0)
  there = lesson({ files_changed: ['src/orders.rs'] })
  act(() => stream.durable(1, 'LessonsChanged', null, { project_id: 'p1' }))
  await until(() => app.text().includes('Its files that changed since: src/orders.rs'))
})
