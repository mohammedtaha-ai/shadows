// @vitest-environment happy-dom
//
// The page at `/`: a new session ready to write in, standing where it will stay
// from its first frame.

import { act } from 'react'
import { afterEach, expect, it, vi } from 'vitest'
import { projectFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type TestApp, choose, startApp, until } from '@/test/test-app'

let app: TestApp | null = null
afterEach(() => {
  app?.unmount()
  app = null
  localStorage.clear()
  vi.restoreAllMocks()
})

const greeting = () => document.querySelector('main p.font-display')
const stars = () => document.querySelector('main [data-starfield]')

it('greets inside the same frame while the projects are read, then holds the draft', async () => {
  const errors = vi.spyOn(console, 'error')
  let answer!: (response: Response) => void
  app = await startApp('/', { ...answers(), 'GET /api/projects': () => new Promise<Response>(resolve => { answer = resolve }) })
  await until(() => document.querySelector('main [role="status"][aria-label="Loading projects…"]') !== null)
  expect(greeting()).not.toBeNull()
  expect(document.querySelector('main h1')?.textContent).toBe('New session')
  expect(document.querySelector('textarea')).toBeNull()

  await act(async () => answer(Response.json([projectFixture])))
  await until(() => document.querySelector('textarea') !== null)
  expect(greeting()).not.toBeNull()
  expect(document.querySelector('main h1')?.textContent).toBe('New session')
  expect(app.path()).toBe('/')
  expect(app.calls.filter(call => !call.startsWith('GET '))).toEqual([])
  // React's warning that a component skipped `use()` after suspending on it.
  expect(errors.mock.calls.flat().filter(part => String(part).includes('use()'))).toEqual([])
})

it('starts on the project last worked in', async () => {
  const second = { ...projectFixture, id: 'p2', slug: 'second', name: 'Second' }
  localStorage.setItem('shadows.last-project', 'p2')
  app = await startApp('/', { ...answers(), 'GET /api/projects': [projectFixture, second] })
  await until(() => app!.button('Project: Second') !== undefined)
})

it('hides the stars and keeps them hidden after a reload', async () => {
  app = await startApp('/', answers())
  await until(() => stars() !== null && app!.button('Hide the stars') !== undefined)
  act(() => app!.button('Hide the stars')!.click())
  expect(stars()).toBeNull()
  app.unmount()
  app = await startApp('/', answers())
  await until(() => app!.button('Show the stars') !== undefined)
  expect(stars()).toBeNull()
})

it('opens the side panel beside a session that has not started', async () => {
  app = await startApp('/', answers())
  await until(() => app!.button('Side panel') !== undefined)
  const toggle = () => app!.button('Side panel')!
  act(() => toggle().click())
  await until(() => toggle().getAttribute('aria-expanded') === 'true')
  expect(document.querySelector('textarea')).not.toBeNull()
  act(() => toggle().click())
  await until(() => toggle().getAttribute('aria-expanded') === 'false')
  expect(app.calls.filter(call => !call.startsWith('GET '))).toEqual([])
})

it('the project menu offers a new project', async () => {
  app = await startApp('/', answers())
  await until(() => app!.button('Project: Demo') !== undefined)
  await choose(app, 'Project: Demo', 'New project')
  await until(() => document.querySelector('[role="dialog"] #new-project-folder') !== null)
})
