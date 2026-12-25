// @vitest-environment happy-dom
//
// The sidebar while a list cannot be read: it says which, offers to read it again, and
// never lets a failed read pass for an empty one or drop what it had read before.
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { Person } from '@/api/person'
import type { ProjectExecution } from '@/api/runs'
import { projectExecutionsQuery } from '@/api/runs'
import { projectsQuery } from '@/api/projects'
import { standingQuery } from '@/api/standing'
import { threadsQuery } from '@/api/threads'
import { projectFixture, threadFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { reading, stands, waits } from '@/test/standing-fixtures'
import { startApp, until, type Answer, type TestApp } from '@/test/test-app'

const english: Person = { name: null, aylul_calls_me: null, language: 'en', theme: 'system', updated_at: null }
const arabic: Person = { ...english, language: 'ar' }
const languages = [
  { language: 'English', person: english, retry: 'Retry', projects: 'The projects could not be read.', threads: 'The conversations could not be read.',
    runs: 'The executors could not be read.', readingRuns: 'Reading the executors…', kept: 'The newest reading failed.',
    readingWaiting: 'Reading how your projects stand…', queueLost: 'How your projects stand could not be read.', queue: 'What waits for you could not be read.', search: 'Search sidebar', filter: 'Filter sidebar', none: 'No matching projects.',
    partial: 'Some conversations could not be searched.', searching: 'Searching the conversations…', pinned: 'Pinned',
    pins: 'Some pinned conversations could not be read.' },
  { language: 'Arabic', person: arabic, retry: 'إعادة المحاولة', projects: 'تعذّرت قراءة المشاريع.', threads: 'تعذّرت قراءة المحادثات.',
    runs: 'تعذّرت قراءة المنفِّذين.', readingRuns: 'جارٍ قراءة المنفِّذين…', kept: 'وتعذّرت القراءة بعده.',
    readingWaiting: 'جارٍ قراءة حال مشاريعك…', queueLost: 'تعذّرت قراءة حال مشاريعك.', queue: 'تعذّرت قراءة ما ينتظرك.', search: 'البحث في الشريط الجانبي', filter: 'تصفية الشريط الجانبي', none: 'لا توجد مشاريع مطابقة.',
    partial: 'تعذّر البحث في بعض المحادثات.', searching: 'جارٍ البحث في المحادثات…', pinned: 'المثبّتة',
    pins: 'تعذّرت قراءة بعض المحادثات المثبّتة.' },
]

const fails = () => Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'database is locked' }, { status: 500 })
const never = () => new Promise<Response>(() => {})
const run = (state: ProjectExecution['state']): ProjectExecution => ({
  id: 'a1', harness: 'claude-code', model: 'fake-large', number: 1, started_at: '2026-11-01T12:00:00Z', state,
  task: 1, task_title: 'Paint the page', thread_id: 't1', version: 1, workflow_id: 'w1',
})

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null; window.localStorage.clear() })

async function open(person: Person, overrides: Record<string, Answer>, url = '/projects/p1/settings') {
  return app = await startApp(url, { ...answers({ person }), 'GET /api/projects/p1/executions': [], ...overrides }, person)
}
const sidebar = () => document.querySelector('#app-sidebar') as HTMLElement
const said = () => sidebar().textContent ?? ''
/** The way to read again, beside the words that say what is missing. */
const retryBy = (words: string, label: string) =>
  [...sidebar().querySelectorAll('button')].find(button => button.textContent === label && button.parentElement?.textContent?.includes(words))
const reads = (a: TestApp, call: string) => a.calls.filter(made => made === call).length

it.each(languages)('says the projects could not be read, and reads them again, in $language', async t => {
  let down = true
  await open(t.person, { 'GET /api/projects': () => down ? fails() : Response.json([projectFixture]) }, '/projects')
  await until(() => said().includes(t.projects))
  down = false
  act(() => retryBy(t.projects, t.retry)!.click())
  await until(() => said().includes('Demo'))
  expect(said()).not.toContain(t.projects)
})

it.each(languages)('keeps the projects of the last read and says they are not refreshed, in $language', async t => {
  let down = false
  const a = await open(t.person, { 'GET /api/projects': () => down ? fails() : Response.json([projectFixture]) }, '/projects')
  await until(() => said().includes('Demo'))
  down = true
  await act(async () => { await a.queryClient.refetchQueries(projectsQuery) })
  await until(() => said().includes(t.kept))
  expect(said()).toContain('Demo')
})

it.each(languages)('tells unread conversations from none, and reads only them again, in $language', async t => {
  let down = true
  const a = await open(t.person, { 'GET /api/projects/p1/threads': () => down ? fails() : Response.json([threadFixture]) })
  await until(() => said().includes(t.threads))
  const projects = reads(a, 'GET /api/projects')
  down = false
  act(() => retryBy(t.threads, t.retry)!.click())
  await until(() => said().includes(threadFixture.title))
  expect(said()).not.toContain(t.threads)
  expect(reads(a, 'GET /api/projects')).toBe(projects)
  down = true
  await act(async () => { await a.queryClient.refetchQueries(threadsQuery('p1')) })
  await until(() => said().includes(t.kept))
  expect(said()).toContain(threadFixture.title)
})

it.each(languages)('tells unread executors from none, in $language', async t => {
  let answer: ((response: Response) => void) | undefined
  let read = (): Response | Promise<Response> => new Promise<Response>(resolve => { answer = resolve })
  const a = await open(t.person, { 'GET /api/projects/p1/executions': () => read() })
  await until(() => said().includes(t.readingRuns))
  read = () => Response.json([run('committed')])
  await act(async () => answer!(fails()))
  await until(() => said().includes(t.runs))
  act(() => retryBy(t.runs, t.retry)!.click())
  await until(() => !said().includes(t.runs) && !said().includes(t.readingRuns))
  read = fails
  await act(async () => { await a.queryClient.refetchQueries(projectExecutionsQuery('p1')) })
  await until(() => said().includes(t.kept))
})

it.each(languages)('never shows an unread queue as an empty one, in $language', async t => {
  let answer: ((response: Response) => void) | undefined
  let read = (): Response | Promise<Response> => new Promise<Response>(resolve => { answer = resolve })
  const a = await open(t.person, { 'GET /api/standing': () => read() })
  const today = () => sidebar().querySelector('a[href="/today"]')!
  const says = (host: Element, label: string) => host.querySelector(`[role="img"][aria-label="${label}"]`) !== null
  await until(() => says(today(), t.readingWaiting))
  await act(async () => answer!(fails()))
  await until(() => said().includes(t.queue))
  expect(says(today(), t.queueLost)).toBe(true)
  read = () => Response.json(reading([stands(projectFixture, { waiting: [waits('question', 'Which store first?')] })]))
  act(() => retryBy(t.queue, t.retry)!.click())
  await until(() => today().textContent?.endsWith('1') === true)
  expect(said()).not.toContain(t.queue)
  // A refresh that fails keeps the marks and says how old they are.
  read = fails
  await act(async () => { await a.queryClient.refetchQueries(standingQuery) })
  await until(() => said().includes(t.kept))
  expect(today().textContent?.endsWith('1')).toBe(true)
  expect(says(today(), t.queueLost)).toBe(true)
})

it.each(languages)('does not say nothing matches before every conversation was searched, in $language', async t => {
  let read: () => Response | Promise<Response> = never
  const second = { ...projectFixture, id: 'p2', slug: 'second', name: 'Second' }
  const a = await open(t.person, {
    'GET /api/projects': [projectFixture, second],
    'GET /api/projects/p2/waiting': { items: [], answered: [] },
    'GET /api/projects/p2/threads': () => read(),
  })
  await until(() => said().includes('Second'))
  act(() => a.button(t.search)!.click())
  const input = document.querySelector<HTMLInputElement>(`input[aria-label="${t.filter}"]`)!
  const type = (text: string) => act(() => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(input, text)
    input.dispatchEvent(new Event('input', { bubbles: true }))
  })
  type('invoices')
  await until(() => said().includes(t.searching))
  expect(said()).not.toContain(t.none)
  type('')
  read = fails
  await act(async () => { await a.queryClient.cancelQueries(threadsQuery('p2')) })
  type('invoices')
  await until(() => said().includes(t.partial))
  expect(said()).not.toContain(t.none)
  read = () => Response.json([])
  act(() => retryBy(t.partial, t.retry)!.click())
  await until(() => said().includes(t.none))
  expect(said()).not.toContain(t.partial)
})

it.each(languages)('keeps the Pinned group while its conversations cannot be read, in $language', async t => {
  window.localStorage.setItem('shadows.sidebar.pinned', JSON.stringify([{ project: 'p1', thread: 't1' }]))
  let down = true
  await open(t.person, { 'GET /api/projects/p1/threads': () => down ? fails() : Response.json([threadFixture]) }, '/projects')
  await until(() => said().includes(t.pins))
  expect(said()).toContain(t.pinned)
  down = false
  act(() => retryBy(t.pins, t.retry)!.click())
  await until(() => sidebar().querySelector('#pinned-section')?.textContent?.includes(threadFixture.title) === true)
  expect(said()).not.toContain(t.pins)
})