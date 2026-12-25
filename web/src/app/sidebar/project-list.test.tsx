// @vitest-environment happy-dom
//
// The projects as a tree on Home: each folds on its own, several stay open,
// the open set outlives a reload, and a row's `+` opens a new conversation's
// draft, which makes nothing on the daemon.

import { act } from 'react'
import { afterEach, describe, expect, it } from 'vitest'
import type { Answer } from '@/test/test-app'
import { threadsQuery } from '@/api/threads'
import { projectsQuery } from '@/api/projects'
import { waitingQuery } from '@/api/design'
import { conversationRolesFixture, projectFixture, threadFixture, waitingVision } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type TestApp, startApp, until } from '@/test/test-app'

const second = { ...projectFixture, id: 'p2', slug: 'second', name: 'Second', directory: null }
const secondThread = { ...threadFixture, id: 't2', project_id: 'p2', title: 'Other talk' }

function twoProjects(): Record<string, Answer> {
  return {
    ...answers(),
    'GET /api/projects': [projectFixture, second],
    'GET /api/projects/p2/threads': [secondThread],
    'GET /api/projects/p2/workflows': [],
  }
}

/** The fold button of the project named `name`. */
const toggleOf = (name: string) =>
  [...document.querySelectorAll<HTMLButtonElement>('#app-sidebar button[aria-expanded]')].find((b) =>
    b.textContent?.includes(name),
  )
const expanded = (name: string) => toggleOf(name)?.getAttribute('aria-expanded') === 'true'
const link = (text: string) =>
  [...document.querySelectorAll('nav a')].find((a) => a.textContent?.trim() === text)

/** Types into the sidebar's filter the way a person does. */
function typeFilter(text: string) {
  const input = document.querySelector<HTMLInputElement>('input[aria-label="Filter sidebar"]')!
  const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!
  act(() => { set.call(input, text); input.dispatchEvent(new Event('input', { bubbles: true })) })
}

let app: TestApp | null = null
afterEach(() => {
  app?.unmount()
  app = null
  window.localStorage.clear()
})

it('same_title_distinct_roles', async () => {
  const title = 'مراجعة الواجهة'
  const planner = { ...threadFixture, title }
  const codexPlanner = { ...planner, id: 'p-codex', harness: 'codex' }
  const designer = { ...planner, id: 'd1', agent_role: 'ui_ux', design_origin: 'standalone', harness: 'codex' }
  const reviewer = { ...planner, id: 'r1', agent_role: 'reviewer' }
  const a = app = await startApp('/projects/p1/threads/t1', {
    ...answers(),
    'GET /api/projects/p1/threads': [planner, codexPlanner, designer, reviewer],
    'GET /api/projects/p1/conversation-roles': {
      ...conversationRolesFixture, roles: [...conversationRolesFixture.roles,
        { id: 'reviewer', label: 'Delivery Reviewer', icon_key: 'future-key', tone: 'future-tone', entry_modes: [], harnesses: [] }],
    },
  })
  const linkFor = (id: string) => a.container.querySelector(`#app-sidebar a[href="/projects/p1/threads/${id}"]`)
  await until(() => linkFor('r1') !== null)
  await until(() => linkFor('t1')?.getAttribute('aria-label') === `${title} · Planner`)
  expect(linkFor('t1')?.getAttribute('aria-current')).toBe('page')
  expect(linkFor('d1')?.getAttribute('aria-label')).toBe(`${title} · UI/UX Designer`)
  expect(linkFor('r1')?.getAttribute('aria-label')).toBe(`${title} · Delivery Reviewer`)
  const art = (id: string) => linkFor(id)?.querySelector('svg')
  expect(art('t1')?.getAttribute('aria-hidden')).toBe('true')
  expect(art('d1')?.getAttribute('width')).toBe('16')
  expect(linkFor('d1')?.querySelector('[dir="auto"]')?.textContent).toBe(title)
  const shape = (id: string) => art(id)?.querySelector('path')?.getAttribute('d')
  expect(shape('t1')).toBeTruthy()
  expect(shape('p-codex')).toBe(shape('t1'))
  expect(new Set([shape('t1'), shape('d1'), shape('r1')]).size).toBe(3)
})

it('a_folded_project_shows_the_dot_and_the_open_sidebar_link_comes_first', async () => {
  const a = app = await startApp('/', {
    ...twoProjects(),
    'GET /api/projects/p2/waiting': { items: [waitingVision], answered: [] },
  })
  const dot = () => a.container.querySelector('#app-sidebar [role="img"][aria-label="Waiting for you"]')
  await until(() => dot() !== null)
  expect(expanded('Second')).toBe(false)
  expect(a.container.querySelector('#app-sidebar a[href="/projects/p2/waiting"]')).toBeNull()
  act(() => toggleOf('Second')?.click())
  const section = a.container.querySelector('#project-p2-section')!
  await until(() => section.querySelector('a')?.getAttribute('href') === '/projects/p2/waiting')
  expect(section.querySelector('a')?.textContent).toContain('1')
  // Open, the project says it in words; the dot is for the folded one.
  expect(dot()).toBeNull()
})

it('a_decline_elsewhere_removes_the_card_and_counts_down', async () => {
  let declined = false
  const a = app = await startApp('/projects/p1/waiting', {
    ...answers(),
    'GET /api/projects/p1/waiting': () => Response.json({
      items: declined ? [] : [waitingVision], answered: [],
    }),
  })
  const link = () => a.container.querySelector('a[href="/projects/p1/waiting"]')
  const source = () => a.sources.find(stream => new URL(stream.url).pathname.endsWith('/p1/events'))
  await until(() => a.text().includes('Ship the terminal tool') && source() !== undefined)
  expect(link()?.textContent).toContain('1')
  act(() => source()?.caughtUp(0))
  await until(() => a.queryClient.isFetching({ queryKey: waitingQuery('p1').queryKey }) === 0)
  declined = true
  act(() => source()?.durable(1, 'VisionProposalDeclined', null, { project_id: 'p1', proposal_id: waitingVision.id }))
  await until(() => a.text().includes('Nothing is waiting for you.'))
  expect(link()?.textContent?.trim()).toBe('Waiting for you')
  expect(a.container.querySelector('#app-sidebar [role="img"][aria-label="Waiting for you"]')).toBeNull()
})

describe('the project tree', () => {
  it('shows project skeletons until the first answer, then replaces them with projects', async () => {
    let answer!: (response: Response) => void
    const pending = new Promise<Response>(resolve => { answer = resolve })
    const a = app = await startApp('/projects', { ...answers(), 'GET /api/projects': () => pending })
    const loading = () => a.container.querySelector('[role="status"][aria-label="Loading projects…"]')
    try {
      await until(() => loading() !== null)
      expect(loading()?.querySelector('[data-slot="skeleton"]')).not.toBeNull()
      expect(a.text()).not.toContain('Create your first project')
    } finally {
      await act(async () => { answer(Response.json([projectFixture])) })
    }
    await until(() => a.container.querySelector('h2')?.textContent === 'Demo')
    expect(loading()).toBeNull()
  })

  it('keeps the project cards visible during a background refresh', async () => {
    let answer!: (response: Response) => void
    const pending = new Promise<Response>(resolve => { answer = resolve })
    let refreshing = false
    const a = app = await startApp('/projects', { ...answers(),
      'GET /api/projects': () => refreshing ? pending : Response.json([projectFixture]),
    })
    await until(() => a.container.querySelector('h2')?.textContent === 'Demo')
    refreshing = true
    act(() => { void a.queryClient.invalidateQueries({ queryKey: projectsQuery.queryKey, exact: true }) })
    try {
      await until(() => a.calls.filter(call => call === 'GET /api/projects').length === 2)
      expect(a.container.querySelector('h2')?.textContent).toBe('Demo')
      expect(a.container.querySelector('[aria-label="Loading projects…"]')).toBeNull()
    } finally {
      await act(async () => { answer(Response.json([])) })
    }
    await until(() => a.text().includes('Create your first project'))
  })

  it('replaces project skeletons with the daemon failure and retry control', async () => {
    const a = app = await startApp('/', { ...answers(), 'GET /api/projects': () =>
      Response.json({ code: 'unavailable', message: 'Daemon unavailable' }, { status: 503 }),
    })
    await until(() => a.button('Try again') !== undefined)
    expect(a.container.querySelector('[aria-label="Loading projects…"]')).toBeNull()
    expect(a.container.querySelector('[aria-label="Loading project list…"]')).toBeNull()
  })

  it('folds each project on its own, keeps the conversation, and remembers across a reload', async () => {
    const a = (app = await startApp('/projects/p1/threads/t1', twoProjects()))
    // The URL's project opens by itself; the other stays folded.
    await until(() => link('Conversation 1') !== undefined)
    expect(expanded('Demo')).toBe(true)
    expect(expanded('Second')).toBe(false)
    const demo = toggleOf('Demo')
    expect(document.getElementById(demo?.getAttribute('aria-controls') ?? '')).not.toBeNull()

    // Folding the project that holds the conversation stays on it.
    act(() => toggleOf('Demo')?.click())
    expect(link('Conversation 1')).toBeUndefined()
    expect(a.path()).toBe('/projects/p1/threads/t1')

    // Two open at once.
    act(() => toggleOf('Second')?.click())
    act(() => toggleOf('Demo')?.click())
    await until(() => link('Other talk') !== undefined && link('Conversation 1') !== undefined)
    a.unmount()

    // After a reload elsewhere, both are still open.
    app = await startApp('/', twoProjects())
    await until(() => link('Other talk') !== undefined)
    expect(expanded('Demo')).toBe(true)
    expect(expanded('Second')).toBe(true)
  })

  it('folds each project on its own and remembers across a reload', async () => {
    const a = (app = await startApp('/', twoProjects()))
    await until(() => toggleOf('Demo') !== undefined)
    const demo = toggleOf('Demo')
    expect(document.getElementById(demo?.getAttribute('aria-controls') ?? '')).not.toBeNull()

    // Two open at once.
    act(() => toggleOf('Second')?.click())
    act(() => toggleOf('Demo')?.click())
    await until(() => link('Other talk') !== undefined && link('Conversation 1') !== undefined)
    a.unmount()

    // After a reload elsewhere, both are still open.
    app = await startApp('/', twoProjects())
    await until(() => link('Other talk') !== undefined)
    expect(expanded('Demo')).toBe(true)
    expect(expanded('Second')).toBe(true)
  })

  it('a row’s + opens a draft in that project and creates nothing', async () => {
    const a = (app = await startApp('/', twoProjects()))
    // The folded project's + works without opening it.
    const plus = () =>
      document.querySelector<HTMLAnchorElement>('a[aria-label="New conversation in Second"]')
    await until(() => plus() !== null)
    act(() => plus()?.click())

    await until(() => a.path() === '/projects/p2/new')
    await until(() => a.container.querySelector('textarea') !== null)
    expect(a.calls.filter((c) => c.endsWith('/threads') && c.startsWith('POST'))).toEqual([])
  })

  it('an open project’s conversations are not polled; its stream refreshes them', async () => {
    const a = (app = await startApp('/projects/p1/threads/t1', twoProjects()))
    await until(() => link('Conversation 1') !== undefined)
    const query = a.queryClient.getQueryCache().find({ queryKey: threadsQuery('p1').queryKey })
    expect(query?.options).not.toHaveProperty('refetchInterval')
  })

  it('the filter narrows projects by name and by directory, and says when nothing matches', async () => {
    app = await startApp('/', twoProjects())
    await until(() => toggleOf('Second') !== undefined)
    act(() => document.querySelector<HTMLButtonElement>('button[aria-label="Search sidebar"]')?.click())
    await until(() => document.querySelector('input[aria-label="Filter sidebar"]') !== null)
    typeFilter('sec')
    expect(toggleOf('Demo')).toBeUndefined()
    expect(toggleOf('Second')).toBeDefined()
    typeFilter('work')
    expect(toggleOf('Demo')).toBeDefined()
    expect(toggleOf('Second')).toBeUndefined()
    typeFilter('zzz')
    // Said once every conversation list was searched, since a title may match too.
    await until(() => document.querySelector('#app-sidebar')?.textContent?.includes('No matching projects.') === true)
  })

  it('the search finds a conversation by title inside a folded project', async () => {
    app = await startApp('/', twoProjects())
    await until(() => toggleOf('Second') !== undefined)
    act(() => document.querySelector<HTMLButtonElement>('button[aria-label="Search sidebar"]')?.click())
    await until(() => document.querySelector('input[aria-label="Filter sidebar"]') !== null)
    typeFilter('other')
    await until(() => link('Other talk') !== undefined)
    expect(toggleOf('Demo')).toBeUndefined()
    expect(document.querySelector('[aria-controls="project-p2-tools"]')).toBeNull()
  })

  it('Escape closes the search and clears the filter', async () => {
    app = await startApp('/', twoProjects())
    await until(() => toggleOf('Second') !== undefined)
    act(() => document.querySelector<HTMLButtonElement>('button[aria-label="Search sidebar"]')?.click())
    await until(() => document.querySelector('input[aria-label="Filter sidebar"]') !== null)
    typeFilter('sec')
    expect(toggleOf('Demo')).toBeUndefined()
    const input = document.querySelector('input[aria-label="Filter sidebar"]')!
    act(() => { input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })) })
    expect(document.querySelector('input[aria-label="Filter sidebar"]')).toBeNull()
    expect(toggleOf('Demo')).toBeDefined()
  })
})
