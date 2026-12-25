// @vitest-environment happy-dom
//
// What stands under a new session's box: short, in order, never in the way of writing, and never
// answering anything by itself.
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { Person } from '@/api/person'
import { standingQuery } from '@/api/standing'
import { projectFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { at, lost, open as unsettled, reading, secondsAgo, stands, stopped, task, waits, works } from '@/test/standing-fixtures'
import { startApp, typeInto, until, type Answer, type TestApp } from '@/test/test-app'

const english: Person = { name: null, aylul_calls_me: null, language: 'en', theme: 'system', updated_at: null }
const arabic: Person = { ...english, language: 'ar' }
const clinic = { ...projectFixture, id: 'p2', slug: 'clinic', name: 'Clinic' }

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null; localStorage.clear() })

async function open(person: Person, standing: Answer, overrides: Record<string, Answer> = {}) {
  return app = await startApp('/', {
    ...answers({ person }), 'GET /api/projects': [projectFixture, clinic], 'GET /api/projects/p2/threads': [], 'GET /api/aylul/permissions': [],
    'GET /api/standing': standing, ...overrides,
  }, person)
}
const page = () => document.querySelector('main') as HTMLElement
const said = () => page().textContent ?? ''
const box = () => page().querySelector('textarea')
const place = () => page().querySelector('[data-start]')?.getAttribute('data-start')
const needs = (name: string) => page().querySelector<HTMLElement>(`section[aria-label="${name}"]`)
const titles = (host: Element | null) => [...host?.querySelectorAll('li a bdi[dir="auto"].font-medium') ?? []].map(title => title.textContent)
const fold = (start: string) => [...page().querySelectorAll<HTMLButtonElement>('button[aria-expanded]')].find(button => button.textContent?.startsWith(start))
const settle = () => act(async () => { await new Promise(resolve => setTimeout(resolve, 30)) })

const languages = [
  { language: 'English', person: english, needs: 'Needs you', all: 'All 6', stopped: 'Stopped: signed out · Clinic · and 1 more', working: 'Working: Count the parts · Demo',
    clear: 'All clear as of', parts: 'Some parts could not be read: proposals (Clinic)', retry: 'Retry' },
  { language: 'Arabic', person: arabic, needs: 'يحتاج إليك', all: 'الكل: 6', stopped: 'توقّف: يحتاج تسجيل الدخول · Clinic · وواحد غيره', working: 'قيد التنفيذ: Count the parts · Demo',
    clear: 'كل شيء على ما يرام حتى', parts: 'تعذّرت قراءة بعض الأجزاء: الاقتراحات (Clinic)', retry: 'إعادة المحاولة' },
]

it.each(languages)('shows the first few that need the person and folds the rest, in $language', async t => {
  await open(t.person, reading([
    stands(projectFixture, {
      waiting: [1, 2, 3, 4, 5].map(n => waits('decision', `Choice ${n}`, { since: secondsAgo(90_000 - n), at: at({ item_id: `d${n}` }) })),
      stopped: [stopped('no_commit', 'Paint the page')], working: [works('Count the parts', { at: task(2, 'a2') })],
    }),
    stands(clinic, { waiting: [waits('question', 'Which store first?')], stopped: [stopped('sign_in', 'Read the docs')] }),
  ]))
  await until(() => needs(t.needs) !== null)
  // The one that holds an agent up leads, though it came last; the rest is one link away.
  expect(titles(needs(t.needs))).toEqual(['Which store first?', 'Choice 1', 'Choice 2', 'Choice 3'])
  expect([...needs(t.needs)!.querySelectorAll('a')].find(link => link.textContent === t.all)?.getAttribute('href')).toBe('/today')
  // The most serious stop is named with its cause and its project, never as a bare count.
  const stop = fold(t.stopped)!
  expect(stop.querySelector('bdi')?.textContent).toBe('Clinic')
  expect(stop.getAttribute('aria-expanded')).toBe('false')
  expect(said()).not.toContain('Read the docs')
  act(() => stop.click())
  expect(titles(document.getElementById(stop.getAttribute('aria-controls')!))).toEqual(['Read the docs', 'Paint the page'])
  expect(fold(t.working)).toBeDefined()
  expect(said()).not.toContain(t.clear)
})

it.each(languages)('names what could not be read, and calls it clear only once it was, in $language', async t => {
  let whole = false
  await open(t.person, () => Response.json(reading([stands(projectFixture), stands(clinic, whole ? {} : { unread: [lost('proposals')] })])))
  await until(() => said().includes(t.parts))
  expect(said()).not.toContain(t.clear)
  whole = true
  act(() => [...page().querySelectorAll('button')].find(button => button.textContent === t.retry)!.click())
  await until(() => said().includes(t.clear))
  expect(said()).not.toContain(t.parts)
})

it('says what is not settled when nothing else is there to say', async () => {
  await open(english, reading([stands(projectFixture, { unsettled: [unsettled('no_longer_holds', 'Paint the page')] })]))
  await until(() => said().includes('Not settled yet: done, but a check did not pass · Demo'))
  expect(said()).not.toContain('All clear')
})

it('lists a finished work that waits among what needs the person, and calls nothing clear beside it', async () => {
  await open(english, reading([stands(projectFixture, { waiting: [waits('result', 'Paint the page', { agent: 'Executor', at: task(1) })] })]))
  await until(() => titles(needs('Needs you')).join() === 'Paint the page')
  expect(said()).not.toContain('All clear')
})

it('lifts the box over rows to read, and leaves it in its place where there are none', async () => {
  const a = await open(english, reading([stands(projectFixture, { stopped: [stopped('no_commit', 'Paint the page')] })]))
  await until(() => fold('Stopped: ') !== undefined && box() !== null)
  expect(place()).toBe('raised')
  a.unmount()
  // Opened again it stands there at once, before the reading comes; then nothing is left to read.
  let answer!: (response: Response) => void
  await open(english, () => new Promise<Response>(resolve => { answer = resolve }))
  await until(() => place() !== undefined)
  expect(place()).toBe('raised')
  await act(async () => answer(Response.json(reading([stands(projectFixture)]))))
  await until(() => said().includes('All clear as of') && place() === 'low')
})

it('never moves the box under words already written in it', async () => {
  let standing = reading([stands(projectFixture)])
  const a = await open(english, () => Response.json(standing))
  await until(() => said().includes('All clear as of') && box() !== null)
  typeInto(box()!, 'Paint the shop')
  standing = reading([stands(projectFixture, { waiting: [waits('question', 'Which store first?')] })])
  await act(async () => { await a.queryClient.refetchQueries(standingQuery) })
  await until(() => titles(needs('Needs you')).length === 1)
  expect(place()).toBe('low')
})

it('opens with the cursor in the box, and Enter there answers no permission', async () => {
  const request = { request_id: 'r1', thread_id: 't1', agent: 'work', title: 'Delete the old build', options: [{ option_id: 'allow', name: 'Allow once', kind: 'allow_once' }], asked_at: '2026-11-01T12:00:00Z' }
  const a = await open(english, reading([stands(projectFixture, { waiting: [waits('permission', 'Delete the old build', { at: at({ request_id: 'r1', thread_id: 't1' }) })] })]), { 'GET /api/aylul/permissions': [request] })
  await until(() => a.button('Allow once: Delete the old build') !== undefined && box() !== null)
  await until(() => document.activeElement === box())
  const enter = () => act(() => { box()!.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true })) })
  enter()
  typeInto(box()!, 'yes')
  enter()
  await settle()
  expect(a.calls.filter(call => call.includes('/permissions/'))).toEqual([])
})

it('comes back to the row it was left by, with its list open', async () => {
  const a = await open(english, reading([stands(projectFixture, { stopped: [stopped('no_commit', 'Paint the page', { at: task(1, 'a7') }), stopped('restart', 'Draw the logo', { at: task(2, 'a8') })] })]))
  await until(() => fold('Stopped: ') !== undefined)
  act(() => fold('Stopped: ')!.click())
  const row = () => [...page().querySelectorAll('a')].find(link => link.textContent?.includes('Draw the logo'))
  act(() => { row()!.focus(); row()!.click() })
  await until(() => a.path() === '/projects/p1/workflows/w1/versions/1/tasks/2')
  act(() => window.history.back())
  await until(() => a.path() === '/' && row() !== undefined && document.activeElement === row())
})
