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
import { completedOperation, conversationRolesFixture, projectFixture, threadFixture, waitingVision } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { at, lost, reading, stands, stopped, waits, works } from '@/test/standing-fixtures'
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

/** What the marks of `host` say to a screen reader. */
const marksOf = (host: Element | null | undefined) =>
  [...host?.querySelectorAll('[data-standing] [role="img"]') ?? []].map(mark => mark.getAttribute('aria-label'))

it('a_folded_project_shows_its_mark_and_the_open_one_leads_to_its_proposals_first', async () => {
  const proposal = waits('vision', 'Sell books', { at: at({ thread_id: 't2', item_id: 'v1' }) })
  const a = app = await startApp('/', {
    ...twoProjects(),
    'GET /api/standing': reading([stands(projectFixture), stands(second, { waiting: [proposal, waits('question', 'Which store first?', { at: at({ thread_id: 't2' }) })] })]),
  })
  await until(() => marksOf(toggleOf('Second')).length === 1)
  expect(expanded('Second')).toBe(false)
  expect(marksOf(toggleOf('Second'))).toEqual(['Needs you: 2'])
  expect(marksOf(toggleOf('Demo'))).toEqual([])
  expect(a.container.querySelector('#app-sidebar a[href="/projects/p2/waiting"]')).toBeNull()
  act(() => toggleOf('Second')?.click())
  const section = a.container.querySelector('#project-p2-section')!
  await until(() => section.querySelector('a')?.getAttribute('href') === '/projects/p2/waiting' && section.querySelector('[data-thread-row="t2"]') !== null)
  // The proposals' page holds one of the two; the question is on its conversation.
  expect(marksOf(section.querySelector('a'))).toEqual(['Needs you'])
  expect(marksOf(section.querySelector('[data-thread-row="t2"]'))).toEqual(['Needs you: 2'])
})

it('an open conversation whose turn ended still says that it waits for an answer', async () => {
  app = await startApp('/projects/p1/threads/t1', {
    ...answers(),
    'GET /api/threads/t1/operations': [completedOperation(null)],
    'GET /api/standing': reading([stands(projectFixture, { waiting: [waits('question', 'Which store first?')] })]),
  })
  const row = () => document.querySelector('[data-thread-row="t1"]')
  // The conversation said that its turn ended, and the row heard it.
  await until(() => marksOf(toggleOf('Demo')).length === 1 && [...document.querySelectorAll('main *')].some(one => one.textContent === 'Completed'))
  expect(row()?.getAttribute('aria-current')).toBe('page')
  expect(marksOf(row())).toEqual(['Needs you'])
})

it.each([
  ['needs you', ['waiting', 'stopped', 'unread', 'quiet', 'working'], 'Needs you'],
  ['stopped, with its cause', ['stopped', 'unread', 'quiet', 'working'], 'Stopped: signed out'],
  ['could not be read', ['unread', 'quiet', 'working'], 'Could not be read'],
  ['quiet', ['quiet', 'working'], 'Quiet since'],
  ['working', ['working'], 'Working'],
] as const)('a heading over several states says %s first', async (_, states, says) => {
  const has = (state: string) => (states as readonly string[]).includes(state)
  app = await startApp('/projects', {
    ...answers(),
    'GET /api/standing': reading([stands(projectFixture, {
      waiting: has('waiting') ? [waits('question', 'Which store first?')] : [],
      stopped: has('stopped') ? [stopped('no_commit', 'Paint the page'), stopped('sign_in', 'Read the docs')] : [],
      unread: has('unread') ? [lost('proposals')] : [],
      working: [works('Wire the form'), ...has('quiet') ? [works('Count the parts', { quiet: true })] : []],
    })]),
  })
  await until(() => marksOf(toggleOf('Demo')).length === 1)
  expect(marksOf(toggleOf('Demo'))[0]).toContain(says)
})

it('a_decline_elsewhere_removes_the_card_and_the_mark', async () => {
  let declined = false
  const a = app = await startApp('/projects/p1/waiting', {
    ...answers(),
    'GET /api/projects/p1/waiting': () => Response.json({
      items: declined ? [] : [waitingVision], answered: [],
    }),
    'GET /api/standing': () => Response.json(reading([stands(projectFixture, { waiting: declined ? [] : [waits('vision', 'Ship the terminal tool', { at: at({ item_id: waitingVision.id }) })] })])),
  })
  const proposals = () => a.container.querySelector('#app-sidebar a[href="/projects/p1/waiting"]')
  const source = () => a.sources.find(stream => new URL(stream.url).pathname.endsWith('/p1/events'))
  await until(() => a.text().includes('Ship the terminal tool') && source() !== undefined && marksOf(proposals()).length === 1)
  expect(marksOf(toggleOf('Demo'))).toEqual(['Needs you'])
  act(() => source()?.caughtUp(0))
  await until(() => a.queryClient.isFetching({ queryKey: waitingQuery('p1').queryKey }) === 0)
  declined = true
  act(() => source()?.durable(1, 'VisionProposalDeclined', null, { project_id: 'p1', proposal_id: waitingVision.id }))
  await until(() => a.text().includes('No proposal is waiting for you.') && marksOf(proposals()).length === 0)
  expect(proposals()?.textContent?.trim()).toBe('Proposals')
  expect(marksOf(toggleOf('Demo'))).toEqual([])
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

  it('Enter takes the words on to the search over everything', async () => {
    app = await startApp('/', twoProjects())
    await until(() => toggleOf('Second') !== undefined)
    act(() => document.querySelector<HTMLButtonElement>('button[aria-label="Search sidebar"]')?.click())
    await until(() => document.querySelector('input[aria-label="Filter sidebar"]') !== null)
    typeFilter('other')
    act(() => { document.querySelector('input[aria-label="Filter sidebar"]')!.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })) })
    await until(() => document.querySelector<HTMLInputElement>('[role="dialog"] input')?.value === 'other')
    await until(() => document.querySelector('[cmdk-item]')?.textContent?.includes('Other talk') === true)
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
