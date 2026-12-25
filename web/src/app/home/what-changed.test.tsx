// @vitest-environment happy-dom
//
// What came to a project since the person last looked at it: a first visit is told nothing, a later
// one is told all of it, and the last look moves only once a person could have seen the list.
import { act } from 'react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { Person } from '@/api/person'
import { invalidateRecent, type Recent, type RecentChange } from '@/api/recent'
import { projectFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { at, came, change, recently, task } from '@/test/standing-fixtures'
import { startApp, until, type Answer, type TestApp } from '@/test/test-app'

const HOUR = 60 * 60_000
const english: Person = { name: null, aylul_calls_me: null, language: 'en', theme: 'system', updated_at: null }
const arabic: Person = { ...english, language: 'ar' }

let app: TestApp | null = null
let shows: DocumentVisibilityState = 'visible'
/** How far the clock was moved. */
let later = 0
const now = Date.now.bind(Date)
beforeEach(() => {
  shows = 'visible'
  later = 0
  vi.spyOn(Date, 'now').mockImplementation(() => now() + later)
  vi.spyOn(document, 'visibilityState', 'get').mockImplementation(() => shows)
})
afterEach(() => { app?.unmount(); app = null; window.localStorage.clear(); vi.restoreAllMocks() })

const said = () => document.querySelector('main')?.textContent ?? ''
const sinceAsked = () => app!.urls.filter(url => url.includes('/api/recent')).map(url => new URLSearchParams(url.split('?')[1]).get('since')).at(-1)
const recent = (upto: number, items: RecentChange[] | null, over: Partial<Recent> = {}, more = 0) =>
  recently([came(projectFixture, { changes: items === null ? null : { items, more } })], { upto, ...over })

/** Comes to the project's page, or to `url`, where the daemon answers `answer`. */
async function visit(answer: Answer, { url = '/projects/p1', person = english }: { url?: string; person?: Person } = {}) {
  app?.unmount()
  app = await startApp(url, {
    ...answers({ person }), 'GET /api/projects/p1/threads': [], 'GET /api/projects/p1/executions': [],
    'GET /api/projects/p1/code/git': { state: 'no_repository' }, 'GET /api/projects/p1/code/files': { state: 'ready', entries: [], next: null }, 'GET /api/recent': answer,
  }, person)
  await until(() => sinceAsked() !== undefined && said().includes('Demo'))
  return app
}
/** Stays long enough for the look to count. */
const stay = () => act(async () => { await new Promise(resolve => setTimeout(resolve, 2_100)) })

const five = [
  change('question_asked', 'Which store?', { at: at({ thread_id: 't1' }) }), change('task_stopped', 'Pay', { at: task(4) }),
  change('decision_accepted', 'Keep SQLite', { at: at({ item_id: 'D1', version: 1, thread_id: 't1' }) }),
  change('plan_approved', 'Shop', { at: at({ workflow_id: 'w1', version: 2 }) }), change('task_done', 'Cart', { at: task(3), stands_over: 'no_commit' }),
]

it.each([
  { language: 'English', person: english, title: 'What changed since you were last here', nothing: 'Nothing changed since you were last here',
    words: ['New question', 'Task stopped', 'Decision accepted', 'Plan approved', 'Task: Done, not proved'], kept: 'kept in this browser alone' },
  { language: 'Arabic', person: arabic, title: 'ما تغيّر منذ زيارتك الأخيرة', nothing: 'لم يتغيّر شيء منذ زيارتك الأخيرة',
    words: ['سؤال جديد', 'توقّفت مهمة', 'اعتُمد قرار', 'اعتُمدت خطة', 'مهمة: مكتملة بلا إثبات'], kept: 'محفوظ في هذا المتصفّح وحده' },
])('says nothing on a first visit, and tells the next one what came with its places, in $language', async t => {
  await visit(recent(40, null), t)
  expect(sinceAsked()).toBeNull()
  expect(said()).not.toContain(t.title)
  expect(said()).not.toContain(t.nothing)
  await stay()

  later = HOUR
  await visit(recent(90, five), t)
  await until(() => said().includes(t.title))
  expect(sinceAsked()).toBe('p1@40')
  for (const word of t.words) expect(said()).toContain(word)
  expect(said()).toContain(t.kept)
  const places = [...document.querySelectorAll(`section[aria-label="${t.title}"] li a`)].map(link => link.getAttribute('href'))
  expect(places).toEqual(['/projects/p1/threads/t1', '/projects/p1/workflows/w1/versions/1/tasks/4#attempt-a1', '/projects/p1/workspace?view=decisions',
    '/projects/p1/workflows/w1', '/projects/p1/workflows/w1/versions/1/tasks/3#attempt-a1'])
  await stay()

  // Back from one of them soon after, the others are still told; an hour later they are old.
  later += 60_000
  await visit(recent(90, five), t)
  expect(sinceAsked()).toBe('p1@40')
  await stay()
  later += HOUR
  await visit(recent(90, []), t)
  await until(() => said().includes(t.nothing))
  expect(sinceAsked()).toBe('p1@90')
}, 20_000)

it('does not take a page nobody could see, or one passed through, for a visit', async () => {
  await visit(recent(40, null))
  await stay()
  later = HOUR
  shows = 'hidden'
  await visit(recent(90, five))
  await stay()
  shows = 'visible'
  await visit(recent(90, five))
  expect(sinceAsked()).toBe('p1@40')
  later += HOUR
  await visit(recent(95, five))
  expect(sinceAsked()).toBe('p1@40')
}, 20_000)

it('names what it could not read, never calls it nothing, and tells it the next time', async () => {
  await visit(recent(40, null))
  await stay()
  later = HOUR
  await visit(recent(90, [], { unread: [{ part: 'questions', reason: 'x' }] }))
  await until(() => said().includes('Some of what changed could not be read: questions.'))
  expect(said()).not.toContain('Nothing changed')
  await stay()
  later += HOUR
  let down = true
  const a = await visit(() => down ? Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'away' }, { status: 500 }) : Response.json(recent(90, five)))
  await until(() => said().includes('What changed since you were last here could not be read.'))
  expect(sinceAsked()).toBe('p1@40')
  down = false
  await act(async () => { await invalidateRecent(a.queryClient) })
  await until(() => said().includes('Which store?'))
}, 20_000)

it('says on the card how much its page has not shown yet', async () => {
  await visit(recent(40, null))
  await stay()
  await visit(recent(90, five, {}, 2), { url: '/projects' })
  await until(() => said().includes('New since your last visit: 7 or more'))
  expect(sinceAsked()).toBe('p1@40')
  await visit(recent(40, []), { url: '/projects' })
  await until(() => said().includes('Nothing new since your last visit'))
}, 20_000)
