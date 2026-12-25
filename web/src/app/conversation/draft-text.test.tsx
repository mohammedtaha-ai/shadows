// @vitest-environment happy-dom
//
// An unsent draft's words over the real routes: they wait in this browser for their
// own project, also through a reload, reach no other draft, and never come back once
// sent. A reload is the app started again over the same storage.

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { claudeHarness, conversationRolesFixture, planFixture, planListing, projectFixture, threadFixture } from '@/test/contract-fixtures'
import { answers, codexConfigured } from '@/test/fake-daemon'
import { loadTestRouter } from '@/test/load-router'
import { type Answer, type TestApp, choose, menuItem, startApp, typeInto, until } from '@/test/test-app'

const WORDS = 'Local draft 153'
const second = { ...projectFixture, id: 'p2', slug: 'second', name: 'Second', directory: null }

let open: TestApp | null = null
afterEach(() => {
  open?.unmount()
  open = null
  localStorage.clear()
  sessionStorage.clear()
})

function twoProjects(): Record<string, Answer> {
  return {
    ...answers({ harnesses: [claudeHarness, codexConfigured], plans: [planListing(planFixture())] }),
    'GET /api/projects': [projectFixture, second],
    'GET /api/projects/p2/threads': [],
    'GET /api/projects/p2/workflows': [],
    'GET /api/projects/p2/conversation-roles': conversationRolesFixture,
  }
}

const box = () => document.querySelector<HTMLTextAreaElement>('main textarea')
const words = () => box()?.value

async function start(url: string, routes = twoProjects()) {
  const app = open = await startApp(url, routes)
  await until(() => box() !== null)
  return app
}

async function goTo(url: string) {
  const router = await loadTestRouter()
  await act(async () => { await router.navigate({ href: url }) })
  await until(() => box() !== null)
}

async function pick(app: TestApp, from: string, to: string) {
  const trigger = () => app.button(`Project: ${from}`)
  await until(() => trigger() !== undefined)
  act(() => trigger()!.click())
  await until(() => menuItem(to) !== undefined)
  await act(async () => menuItem(to)!.click())
  await until(() => app.button(`Project: ${to}`) !== undefined)
}

async function send(app: TestApp) {
  await until(() => app.button('Send')?.disabled === false)
  await act(async () => app.button('Send')!.click())
}

const stored = () => JSON.stringify([{ ...localStorage }, { ...sessionStorage }])

it('switching the project and coming back keeps each project its own words', async () => {
  const app = await start('/projects/p1/new')
  typeInto(box()!, WORDS)

  await pick(app, 'Demo', 'Second')
  expect(app.path()).toBe('/projects/p2/new')
  expect(words()).toBe('')
  typeInto(box()!, 'For the second')

  await pick(app, 'Second', 'Demo')
  expect(app.path()).toBe('/projects/p1/new')
  expect(words()).toBe(WORDS)
  await pick(app, 'Demo', 'Second')
  expect(words()).toBe('For the second')

  app.unmount()
  await start('/projects/p1/new')
  expect(words()).toBe(WORDS)
  await goTo('/projects/p2/new')
  expect(words()).toBe('For the second')
  expect(app.calls.filter(call => !call.startsWith('GET '))).toEqual([])
})

it('the home page and the project page are one draft', async () => {
  await start('/')
  typeInto(box()!, WORDS)
  await goTo('/projects/p1/new')
  expect(words()).toBe(WORDS)
})

it('a draft about a plan or a part shares its words with neither the plain draft nor each other', async () => {
  await start('/projects/p1/new')
  typeInto(box()!, WORDS)
  await goTo('/projects/p1/new?plan=plan1')
  expect(words()).toBe('')
  typeInto(box()!, 'About the plan')
  await goTo('/projects/p1/new?anchor=part%3Aauth')
  expect(words()).toBe('')
  await goTo('/projects/p1/new?plan=plan1')
  expect(words()).toBe('About the plan')
  await goTo('/projects/p1/new')
  expect(words()).toBe(WORDS)
})

it('taking the plan off a draft carries the words along', async () => {
  const app = await start('/projects/p1/new?plan=plan1')
  typeInto(box()!, WORDS)
  await act(async () => app.button('×')!.click())
  await until(() => !window.location.search.includes('plan'))
  expect(words()).toBe(WORDS)
  await goTo('/projects/p1/new?plan=plan1')
  expect(words()).toBe('')
})

it('comes back addressed to the CLI it was written for', async () => {
  const app = await start('/projects/p1/new')
  await until(() => app.button('Claude Code') !== undefined)
  await choose(app, 'Claude Code', 'Codex')
  await until(() => app.button('Codex') !== undefined)
  typeInto(box()!, WORDS)
  await pick(app, 'Demo', 'Second')
  expect(app.button('Claude Code')).toBeDefined()
  await pick(app, 'Second', 'Demo')
  expect(app.button('Codex')).toBeDefined()
  expect(words()).toBe(WORDS)
})

it('what was sent does not come back', async () => {
  const app = await start('/projects/p1/new', {
    ...twoProjects(), 'POST /api/projects/p1/threads': () => Response.json(threadFixture, { status: 201 }),
  })
  typeInto(box()!, WORDS)
  await send(app)
  await until(() => app.path() === '/projects/p1/threads/t1')
  expect(stored()).not.toContain(WORDS)
  await goTo('/projects/p1/new')
  expect(words()).toBe('')
})

it('leaving while it sends does not bring it back, unless no conversation was made', async () => {
  let answer!: (response: Response) => void
  const app = await start('/projects/p1/new', {
    ...twoProjects(), 'POST /api/projects/p1/threads': () => new Promise<Response>(resolve => { answer = resolve }),
  })
  typeInto(box()!, WORDS)
  await send(app)
  await until(() => answer !== undefined)
  await pick(app, 'Demo', 'Second')
  await pick(app, 'Second', 'Demo')
  expect(words()).toBe('')

  await act(async () => answer(Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'Not saved.' }, { status: 500 })))
  await until(() => words() === WORDS)
  expect(app.path()).toBe('/projects/p1/new')
})

it('a reload brings the words back to the CLI they were written for', async () => {
  const app = await start('/projects/p1/new')
  await until(() => app.button('Claude Code') !== undefined)
  await choose(app, 'Claude Code', 'Codex')
  await until(() => app.button('Codex') !== undefined)
  typeInto(box()!, WORDS)
  app.unmount()
  const again = await start('/projects/p1/new')
  expect(words()).toBe(WORDS)
  await until(() => again.button('Codex') !== undefined)
})

it('a reload that cuts the first send brings the words back, and sent again they make one conversation', async () => {
  const commands = (app: TestApp) => app.bodies.map(body => (body as { command_id?: string }).command_id).filter(Boolean)
  const cut = await start('/projects/p1/new', {
    ...twoProjects(),
    'POST /api/projects/p1/threads': () => Response.json(threadFixture, { status: 201 }),
    'POST /api/threads/t1/turns': () => new Promise<Response>(() => {}),
  })
  typeInto(box()!, WORDS)
  await send(cut)
  await until(() => cut.calls.includes('POST /api/threads/t1/turns'))
  const asked = commands(cut)
  expect(asked).toHaveLength(2)
  cut.unmount()

  const app = await start('/projects/p1/new', {
    ...twoProjects(), 'POST /api/projects/p1/threads': () => Response.json(threadFixture, { status: 201 }),
  })
  expect(words()).toBe(WORDS)
  await send(app)
  await until(() => app.path() === '/projects/p1/threads/t1')
  expect(commands(app)).toEqual(asked)
  expect(stored()).not.toContain(WORDS)
})

it('a first message whose turn never started waits in its conversation, also after a reload', async () => {
  const routes = (): Record<string, Answer> => ({
    ...twoProjects(),
    'POST /api/projects/p1/threads': () => Response.json(threadFixture, { status: 201 }),
    'POST /api/threads/t1/turns': () => Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'Not started.' }, { status: 500 }),
  })
  const app = await start('/projects/p1/new', routes())
  typeInto(box()!, WORDS)
  await send(app)
  await until(() => app.path() === '/projects/p1/threads/t1' && words() === WORDS)
  app.unmount()
  await start('/projects/p1/new', routes())
  expect(words()).toBe('')
  await goTo('/projects/p1/threads/t1')
  await until(() => words() === WORDS)
})

it("a removed project takes its drafts' words with it, and no other project's", async () => {
  let projects = [projectFixture, second]
  const app = await start('/projects/p1/new', {
    ...twoProjects(), 'GET /api/projects': () => Response.json(projects), 'GET /api/projects/p1/threads': [],
    'DELETE /api/projects/p1': () => { projects = [second]; return Response.json(projectFixture) },
  })
  typeInto(box()!, WORDS)
  await goTo('/projects/p2/new')
  typeInto(box()!, 'For the second')
  const router = await loadTestRouter()
  await act(async () => { await router.navigate({ href: '/projects/p1/settings?section=general' }) })
  await until(() => app.button('Remove')?.disabled === false)
  act(() => app.button('Remove')!.click())
  await until(() => app.button('Remove project') !== undefined)
  await act(async () => app.button('Remove project')!.click())
  await until(() => !stored().includes(WORDS))
  expect(stored()).toContain('For the second')
})

it('another window of the same draft shows its words, and lets go of them once they are sent there', async () => {
  await start('/projects/p1/new')
  typeInto(box()!, WORDS)
  const key = Object.keys(localStorage).find(name => localStorage.getItem(name)?.includes(WORDS))!
  const told = (text: string | null) => {
    if (text === null) localStorage.removeItem(key)
    else localStorage.setItem(key, JSON.stringify({ text, at: Date.now() }))
    act(() => { window.dispatchEvent(new StorageEvent('storage', { key })) })
  }
  told(`${WORDS}, longer`)
  expect(words()).toBe(`${WORDS}, longer`)
  told(null)
  expect(words()).toBe('')
})
