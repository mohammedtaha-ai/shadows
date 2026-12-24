// @vitest-environment happy-dom
//
// The day's page and the sidebar's count over the real routes: what waits is never
// passed off as nothing, and a request opens where it is answered.
import { act } from 'react'
import { afterEach, expect, it, vi } from 'vitest'
import { invalidatePermissions } from '@/api/permissions'
import type { Person } from '@/api/person'
import { projectsQuery } from '@/api/projects'
import type { ProjectExecution } from '@/api/runs'
import { answers } from '@/test/fake-daemon'
import { entryOfKind, projectFixture, threadFixture, waitingDecision, waitingVision } from '@/test/contract-fixtures'
import { startApp, until, type Answer, type TestApp } from '@/test/test-app'

const english: Person = { name: null, aylul_calls_me: null, language: 'en', theme: 'system', updated_at: null }
const arabic: Person = { ...english, language: 'ar' }
const second = { ...projectFixture, id: 'p2', slug: 'second', name: 'Second' }
/** The hidden project that holds the assistant's conversations. */
const hidden = { ...projectFixture, id: 'home', slug: 'home', name: 'Home', assistant: true }
const options = [{ option_id: 'allow', name: 'Allow once', kind: 'allow_once' }, { option_id: 'reject', name: 'Reject', kind: 'reject_once' }]
const permission = (request_id: string, thread_id: string, title: string, agent = 'work') =>
  ({ request_id, thread_id, agent, title, options, asked_at: '2026-11-01T12:00:00Z' })
const asked = (request_id: string, thread_id: string, title: string, ordinal: number) =>
  ({ ...entryOfKind(`entry-${request_id}`, 'PermissionAsked', title), thread_id, ordinal, card: { request_id, options } })
const run = (id: string, title: string): ProjectExecution => ({
  id, harness: 'claude-code', model: 'fake-large', number: 1, started_at: '2026-11-01T12:00:00Z', state: 'running',
  task: 1, task_title: title, thread_id: 't1', version: 1, workflow_id: 'w1',
})
const fails = (message: string) => () => Response.json({ code: 'STORAGE_UNAVAILABLE', message }, { status: 500 })
const never = () => new Promise<Response>(() => {})

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null; vi.restoreAllMocks() })

async function open(person: Person, overrides: Record<string, Answer> = {}, url = '/today') {
  return app = await startApp(url, {
    ...answers({ person }),
    'GET /api/aylul/permissions': [],
    'GET /api/projects/p1/executions': [],
    'GET /api/projects/p2/executions': [],
    'GET /api/projects/p2/waiting': { items: [], answered: [] },
    'GET /api/projects/p2/threads': [],
    'GET /api/projects/home/threads': [],
    ...overrides,
  }, person)
}
const page = () => document.querySelector('main') as HTMLElement
const said = () => page().textContent ?? ''
const section = (name: string) => page().querySelector<HTMLElement>(`section[aria-label="${name}"]`)
const retryIn = (name: string, label: string) =>
  [...section(name)?.querySelectorAll('button') ?? []].find(button => button.textContent === label)
const linkTo = (title: string) => [...page().querySelectorAll('a')].find(link => link.textContent?.includes(title))
const reads = (a: TestApp, call: string) => a.calls.filter(made => made === call).length

const languages = [
  { language: 'English', person: english, needs: 'Needs you', runs: 'Running now', retry: 'Retry',
    caughtUp: 'You are all caught up.', nothingWaits: 'Nothing waits for you', nothingRuns: 'Nothing is running',
    reading: 'Reading what waits for you…', readingRuns: 'Reading what runs now…',
    unread: 'Not everything that waits for you could be read.', runsUnread: 'Not everything that runs could be read.',
    partial: '1 thing waits for you, but not everything could be read.', partialRuns: '1 executor is running, but not everything could be read.',
    two: '2 things wait for you.', more: 'More', firstProject: 'Create your first project' },
  { language: 'Arabic', person: arabic, needs: 'يحتاج إليك', runs: 'يعمل الآن', retry: 'إعادة المحاولة',
    caughtUp: 'لا شيء متأخر عليك.', nothingWaits: 'لا شيء ينتظرك', nothingRuns: 'لا شيء قيد التنفيذ',
    reading: 'جارٍ قراءة ما ينتظرك…', readingRuns: 'جارٍ قراءة ما يعمل الآن…',
    unread: 'لم تكتمل قراءة ما ينتظرك.', runsUnread: 'لم تكتمل قراءة ما يعمل الآن.',
    partial: 'أمر واحد ينتظرك، لكن تعذّرت قراءة الباقي.', partialRuns: 'منفِّذ واحد يعمل الآن، لكن تعذّرت قراءة الباقي.',
    two: 'أمور تنتظرك: 2.', more: 'المزيد', firstProject: 'أنشئ مشروعك الأول' },
]

it.each(languages)('says nothing is left only after every read answered, in $language', async t => {
  let answer!: (response: Response) => void
  await open(t.person, { 'GET /api/aylul/permissions': () => new Promise<Response>(resolve => { answer = resolve }) })
  await until(() => said().includes(t.reading) && said().includes(t.nothingRuns))
  expect(said()).not.toContain(t.caughtUp)
  expect(said()).not.toContain(t.nothingWaits)
  await act(async () => answer(Response.json([])))
  await until(() => said().includes(t.caughtUp))
  expect(said()).toContain(t.nothingWaits)
  expect(document.documentElement.dir).toBe(t.person === arabic ? 'rtl' : 'ltr')
})

it.each(languages)('shows what was read beside a failed read, and retries only that, in $language', async t => {
  let down = true
  const a = await open(t.person, {
    'GET /api/aylul/permissions': () => down ? fails('Requests are away.')() : Response.json([permission('r1', 't1', 'Delete the old build')]),
    'GET /api/projects/p1/waiting': { items: [waitingDecision], answered: [] },
  })
  await until(() => said().includes('Requests are away.') && said().includes('Choose SQLx'))
  expect(said()).toContain(t.partial)
  expect(said()).not.toContain(t.caughtUp)
  const [permissions, waiting] = [reads(a, 'GET /api/aylul/permissions'), reads(a, 'GET /api/projects/p1/waiting')]
  down = false
  act(() => retryIn(t.needs, t.retry)!.click())
  await until(() => said().includes('Delete the old build'))
  await until(() => said().includes(t.two))
  expect(said()).not.toContain('Requests are away.')
  expect(reads(a, 'GET /api/aylul/permissions')).toBe(permissions + 1)
  expect(reads(a, 'GET /api/projects/p1/waiting')).toBe(waiting)
})

it.each(languages)('keeps what runs in one project when another’s runs cannot be read, in $language', async t => {
  let down = true
  await open(t.person, {
    'GET /api/projects': [projectFixture, second],
    'GET /api/projects/p1/executions': [run('a1', 'Paint the page')],
    'GET /api/projects/p2/executions': () => down ? fails('Runs are away.')() : Response.json([]),
  })
  await until(() => said().includes('Runs are away.') && said().includes('Paint the page'))
  expect(said()).toContain(t.partialRuns)
  down = false
  act(() => retryIn(t.runs, t.retry)!.click())
  await until(() => !said().includes('Runs are away.'))
  expect(said()).not.toContain(t.partialRuns)
})

it.each(languages)('never says nothing runs while that is unread or failed, in $language', async t => {
  await open(t.person, { 'GET /api/projects/p1/executions': never })
  await until(() => said().includes(t.readingRuns) && said().includes(t.caughtUp))
  expect(said()).not.toContain(t.nothingRuns)
  app?.unmount()
  await open(t.person, { 'GET /api/projects/p1/executions': fails('Runs are away.') })
  await until(() => said().includes(t.runsUnread))
  expect(said()).not.toContain(t.nothingRuns)
  expect(retryIn(t.runs, t.retry)).toBeDefined()
})

it.each(languages)('shows the assistant’s request to a person without a project, in $language', async t => {
  let waiting = [permission('r1', 'home-thread', 'Read your calendar', 'aylul')]
  const a = await open(t.person, {
    'GET /api/projects': [hidden],
    'GET /api/threads/home-thread': { ...threadFixture, id: 'home-thread', project_id: 'home', title: 'Morning chat' },
    'GET /api/aylul/permissions': () => Response.json(waiting),
  })
  await until(() => linkTo('Read your calendar') !== undefined)
  expect(linkTo('Read your calendar')!.getAttribute('href')).toBe('/projects/home/threads/home-thread#permission-r1')
  // The first project is still offered, under what waits.
  expect(said()).toContain(t.firstProject)
  // Settled elsewhere: the hidden project's own stream says so.
  const stream = a.sources.find(source => new URL(source.url).pathname === '/api/projects/home/events')!
  act(() => stream.caughtUp(0))
  waiting = []
  act(() => stream.durable(1, 'PermissionsChanged', null, { request_id: 'r1', state: 'answered' }))
  await until(() => linkTo('Read your calendar') === undefined)
})

it.each(languages)('counts the same on the page and in the More menu, in $language', async t => {
  const a = await open(t.person, {
    'GET /api/projects': [projectFixture, second],
    'GET /api/aylul/permissions': [permission('r1', 't1', 'Delete the old build')],
    'GET /api/projects/p2/waiting': { items: [waitingVision], answered: [] },
  })
  await until(() => said().includes(t.two))
  expect(section(t.needs)!.querySelector('header')!.textContent).toBe(`${t.needs}2`)
  expect(section(t.needs)!.querySelectorAll('li')).toHaveLength(2)
  act(() => a.button(t.more)!.click())
  const today = () => document.querySelector('[role="menuitem"][href="/today"]')
  await until(() => today()?.textContent?.endsWith('2') === true)
})

it.each(languages)('marks the More menu’s count when it is unread or failed, in $language', async t => {
  let answer: ((response: Response) => void) | undefined
  const a = await open(t.person, { 'GET /api/aylul/permissions': () => new Promise<Response>(resolve => { answer = resolve }) }, '/projects')
  await until(() => a.button(t.more) !== undefined)
  act(() => a.button(t.more)!.click())
  const today = () => document.querySelector('[role="menuitem"][href="/today"]')?.textContent ?? ''
  await until(() => answer !== undefined && today().includes(t.reading))
  await act(async () => answer!(fails('Requests are away.')()))
  await until(() => today().includes(t.unread))
})

it('keeps a request that waits on the page while the projects cannot be read', async () => {
  let down = true
  await open(english, {
    'GET /api/projects': () => down ? fails('Projects are away.')() : Response.json([projectFixture]),
    'GET /api/aylul/permissions': [permission('r1', 't1', 'Delete the old build')],
  })
  await until(() => said().includes('Projects are away.') && said().includes('Delete the old build'))
  expect(said()).toContain('1 thing waits for you, but not everything could be read.')
  expect(said()).not.toContain('Create your first project')
  down = false
  act(() => retryIn('Needs you', 'Retry')!.click())
  await until(() => said().includes('1 thing waits for you.') && !said().includes('Projects are away.'))
})

it('keeps the projects already read when a refresh of them fails', async () => {
  let down = false
  const a = await open(english, { 'GET /api/projects': () => down ? fails('Projects are away.')() : Response.json([projectFixture]) }, '/projects')
  await until(() => said().includes('Demo'))
  down = true
  await act(async () => { await a.queryClient.refetchQueries(projectsQuery) })
  await until(() => said().includes('Projects are away.'))
  expect(said()).toContain('Demo')
})

it.each([
  { language: 'English', person: english, more: 'More', allow: 'Permission request' },
  { language: 'Arabic', person: arabic, more: 'المزيد', allow: 'طلب إذن' },
])('opens each of two conversations at its own request, in $language', async t => {
  vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(() => {})
  const planner = { ...threadFixture, id: 't1', project_id: 'p1', title: 'Plan the page' }
  const chat = { ...threadFixture, id: 't2', project_id: 'home', title: 'Morning chat' }
  const a = await open(t.person, {
    'GET /api/projects': [projectFixture, hidden],
    'GET /api/projects/home/threads': [chat],
    'GET /api/projects/home/conversation-roles': { default_role: 'planner', roles: [] },
    'GET /api/threads/t1': planner, 'GET /api/threads/t2': chat,
    'GET /api/threads/t2/operations': [], 'GET /api/threads/t2/anchor': { anchor: null },
    'GET /api/aylul/permissions': [
      permission('r1', 't1', 'Delete the old build'),
      permission('r2', 't2', 'Read your calendar', 'aylul'),
      permission('r3', 't2', 'Read your mail', 'aylul'),
    ],
    'GET /api/threads/t1/entries': [asked('r1', 't1', 'Delete the old build', 1)],
    'GET /api/threads/t2/entries': [asked('r2', 't2', 'Read your calendar', 1), asked('r3', 't2', 'Read your mail', 2)],
  })
  for (const [title, path] of [
    ['Read your mail', '/projects/home/threads/t2'],
    ['Delete the old build', '/projects/p1/threads/t1'],
    ['Read your calendar', '/projects/home/threads/t2'],
  ] as const) {
    await until(() => linkTo(title) !== undefined)
    // A browser puts the focus on the link that is clicked, and it leaves with the page.
    act(() => { linkTo(title)!.focus(); linkTo(title)!.click() })
    await until(() => a.path() === path)
    // The keyboard stands on the very request, not on the conversation's other one.
    await until(() => document.activeElement?.getAttribute('aria-label') === t.allow)
    expect(document.activeElement!.textContent).toContain(title)
    act(() => a.button(t.more)!.click())
    await until(() => document.querySelector('[role="menuitem"][href="/today"]') !== null)
    act(() => document.querySelector<HTMLElement>('[role="menuitem"][href="/today"]')!.click())
  }
})

it('says why a request’s conversation could not be found, and opens it after a retry', async () => {
  let down = true
  await open(english, {
    'GET /api/aylul/permissions': [permission('r1', 't7', 'Delete the old build')],
    'GET /api/threads/t7': () => down ? fails('The conversation is away.')() : Response.json({ ...threadFixture, id: 't7' }),
  })
  await until(() => said().includes('The conversation is away.'))
  expect(linkTo('Delete the old build')).toBeUndefined()
  down = false
  act(() => retryIn('Needs you', 'Retry')!.click())
  await until(() => linkTo('Delete the old build')?.getAttribute('href') === '/projects/p1/threads/t7#permission-r1')
})

it('opens a group member’s request on the group’s page, with the keyboard on it', async () => {
  vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(() => {})
  const group = { id: 'g1', name: 'Team', needs_you: true, created_at: 'now',
    members: [{ slug: 'alpha', name: 'Alpha', thread_id: 'm1' }, { slug: 'beta', name: 'Beta', thread_id: 'm2' }] }
  let down = false
  const a = await open(english, {
    'GET /api/groups': [group], 'GET /api/groups/g1': group, 'GET /api/groups/g1/messages': [],
    'GET /api/aylul/agents': { project_id: 'home', agents: [] },
    'GET /api/threads/m1/operations': [], 'GET /api/threads/m2/operations': [],
    'GET /api/threads/m2': { ...threadFixture, id: 'm2', project_id: 'home' },
    'GET /api/aylul/permissions': () => down ? fails('Requests are away.')()
      : Response.json([permission('r1', 'm1', 'Read a file', 'alpha'), permission('r2', 'm2', 'Run the tests', 'beta')]),
  })
  await until(() => linkTo('Run the tests')?.getAttribute('href') === '/aylul/groups/g1#permission-r2')
  act(() => linkTo('Run the tests')!.click())
  await until(() => a.path() === '/aylul/groups/g1' && document.activeElement?.tagName === 'ARTICLE')
  expect(document.activeElement!.textContent).toContain('Run the tests')
  // A request drawn again after a failed read does not take the keyboard from someone writing.
  const box = page().querySelector('textarea')!
  act(() => box.focus())
  down = true
  await act(async () => { await invalidatePermissions(a.queryClient) })
  await until(() => said().includes('Requests are away.'))
  down = false
  await act(async () => { await invalidatePermissions(a.queryClient) })
  await until(() => said().includes('Run the tests'))
  expect(document.activeElement).toBe(box)
})
