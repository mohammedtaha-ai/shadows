// @vitest-environment happy-dom
//
// A project's pages while a part of them cannot be read: the part says so where it belongs and
// offers to read it again, and what was read before a failed refresh stays, marked as old.
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { Person } from '@/api/person'
import { planFixture, planListing, projectFixture, taskProgress, threadFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { came, reading, recently, stands, waits } from '@/test/standing-fixtures'
import { startApp, until, type Answer, type TestApp } from '@/test/test-app'

const english: Person = { name: null, aylul_calls_me: null, language: 'en', theme: 'system', updated_at: null }
const arabic: Person = { ...english, language: 'ar' }
const languages = [
  { language: 'English', person: english, retry: 'Retry', needs: 'Needs you', runs: 'Finished lately', plans: 'Plans', talks: 'Conversations',
    readingNeeds: 'Reading how your projects stand…', needsLost: 'How your projects stand could not be read.', readingTalks: 'Reading the conversations…', readingStage: 'Reading how far the project is…',
    noTalk: 'No conversation yet.', kept: 'The newest reading failed.', progress: 'Its progress could not be read.',
    taskUnread: 'Could not be read', notStarted: 'Not started', done: 'Done', nothingDone: 'Nothing done yet.',
    stage: 'Not read', card: 'Some of this project could not be read.', noTalkCard: 'No conversation yet' },
  { language: 'Arabic', person: arabic, retry: 'إعادة المحاولة', needs: 'يحتاج إليك', runs: 'انتهى حديثًا', plans: 'الخطط', talks: 'المحادثات',
    readingNeeds: 'جارٍ قراءة حال مشاريعك…', needsLost: 'تعذّرت قراءة حال مشاريعك.', readingTalks: 'جارٍ قراءة المحادثات…', readingStage: 'جارٍ قراءة مرحلة المشروع…',
    noTalk: 'لا محادثات بعد.', kept: 'وتعذّرت القراءة بعده.', progress: 'تعذّرت قراءة التقدّم.',
    taskUnread: 'تعذّرت قراءتها', notStarted: 'لم تبدأ', done: 'المنجزة', nothingDone: 'لم يُنجز شيء بعد.',
    stage: 'لم تُقرأ', card: 'تعذّرت قراءة بعض تفاصيل المشروع.', noTalkCard: 'لا محادثات بعد' },
]

const fails = (message: string) => () => Response.json({ code: 'STORAGE_UNAVAILABLE', message }, { status: 500 })
const never = () => new Promise<Response>(() => {})

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null; window.localStorage.clear() })

async function open(url: string, person: Person, overrides: Record<string, Answer>) {
  return app = await startApp(url, { ...answers({ person, plans: [planListing(planFixture())] }), 'GET /api/projects/p1/executions': [], ...overrides }, person)
}
const page = () => document.querySelector('main') ?? document.body
const said = () => page().textContent ?? ''
const section = (title: string) => page().querySelector<HTMLElement>(`section[aria-label="${title}"]`)
const saidIn = (title: string) => section(title)?.textContent ?? ''
const retryIn = (host: Element | null, label: string) => [...host?.querySelectorAll('button') ?? []].find(button => button.textContent === label)
/** The way to read again nearest under the words that say what is missing. */
const retryBy = (words: string, label: string) =>
  retryIn([...page().querySelectorAll('p')].find(line => line.textContent === words)?.parentElement ?? null, label)
const reads = (a: TestApp, call: string) => a.calls.filter(made => made === call).length
const parts = ['GET /api/standing', ...['executions', 'threads', 'stage'].map(part => `GET /api/projects/p1/${part}`)]

it.each(languages)('the overview says what it is still reading instead of showing nothing, in $language', async t => {
  await open('/projects/p1', t.person, Object.fromEntries(parts.map(part => [part, never])))
  await until(() => said().includes(t.readingNeeds))
  expect(saidIn(t.talks)).toContain(t.readingTalks)
  expect(saidIn(t.talks)).not.toContain(t.noTalk)
  expect(said()).toContain(t.readingStage)
})

it.each(languages)('the overview names each part it could not read and reads only that again, in $language', async t => {
  const down = new Set(parts)
  const a = await open('/projects/p1', t.person, {
    ...Object.fromEntries(parts.map(part => [part, (request: Request) => {
      if (down.has(part)) return fails(`${part.split('/').at(-1)} is away.`)()
      const url = new URL(request.url).pathname
      return Response.json(url.endsWith('standing') ? reading([stands(projectFixture, { waiting: [waits('decision', 'Choose SQLx')] }), stands({ id: 'p2', name: 'Second' }, { waiting: [waits('question', 'Which store first?')] })])
        : url.endsWith('threads') ? [threadFixture] : [])
    }])),
  })
  await until(() => said().includes(t.needsLost) && said().includes('standing is away.') && saidIn(t.runs).includes('executions is away.')
    && saidIn(t.talks).includes('threads is away.') && said().includes('stage is away.'))
  expect(saidIn(t.talks)).not.toContain(t.noTalk)
  const executions = reads(a, 'GET /api/projects/p1/executions')
  down.delete('GET /api/standing')
  act(() => retryBy(t.needsLost, t.retry)!.click())
  await until(() => saidIn(t.needs).includes('Choose SQLx'))
  // What waits in another project is not this page's to list.
  expect(said()).not.toContain('Which store first?')
  down.delete('GET /api/projects/p1/threads')
  act(() => retryIn(section(t.talks), t.retry)!.click())
  await until(() => saidIn(t.talks).includes(threadFixture.title))
  expect(reads(a, 'GET /api/projects/p1/executions')).toBe(executions)

  // A later refresh that fails keeps what was read, and says it is old.
  down.add('GET /api/projects/p1/threads')
  await act(async () => { await a.queryClient.refetchQueries({ predicate: query => JSON.stringify(query.queryKey).includes('threads') }) })
  await until(() => saidIn(t.talks).includes(t.kept))
  expect(saidIn(t.talks)).toContain(threadFixture.title)
})

it.each(languages)('a plan whose progress was not read is marked, and read again from its list, in $language', async t => {
  let down = true
  await open('/projects/p1', t.person, {
    'GET /api/workflows/w1/versions/1/progress': () => down ? fails('Progress is away.')() : Response.json([taskProgress(1, { done: true }), taskProgress(2)]),
  })
  const mark = () => section(t.plans)?.querySelector(`[role="img"][aria-label="${t.progress}"]`) ?? null
  await until(() => mark() !== null && saidIn(t.plans).includes('Progress is away.'))
  down = false
  act(() => retryIn(section(t.plans), t.retry)!.click())
  await until(() => saidIn(t.plans).includes('1/2'))
  expect(mark()).toBeNull()
})

it.each(languages)('the tasks never pass for not started while their progress is unread, in $language', async t => {
  let down = true
  const a = await open('/projects/p1/tasks', t.person, {
    'GET /api/workflows/w1': planFixture(),
    'GET /api/workflows/w1/versions/1/progress': () => down ? fails('Progress is away.')() : Response.json([taskProgress(1, { done: true }), taskProgress(2)]),
  })
  await until(() => said().includes('Progress is away.') && said().includes('Login screen'))
  expect(said()).toContain(t.taskUnread)
  expect(said()).not.toContain(t.notStarted)
  act(() => a.button(t.done)!.click())
  expect(said()).not.toContain(t.nothingDone)
  expect(said()).toContain('Progress is away.')
  down = false
  act(() => retryIn(page(), t.retry)!.click())
  await until(() => said().includes('Schema'))
  expect(said()).not.toContain('Login screen')
})

it.each(languages)('a project’s card says what it could not read and reads it again, in $language', async t => {
  let down = true
  const answer = (value: unknown) => () => down ? fails('Away.')() : Response.json(value)
  await open('/projects', t.person, {
    'GET /api/recent': recently([came(projectFixture)]),
    'GET /api/projects/p1/stage': answer({ stage: 'map', missing: [], drift: [], map_revision: 1, blocking: [] }),
    'GET /api/projects/p1/threads': answer([]),
    'GET /api/standing': answer(reading([stands(projectFixture, { waiting: [waits('question', 'Which store first?')] })])),
  })
  await until(() => said().includes(t.card) && said().includes(t.stage))
  expect(said()).not.toContain(t.needs)
  expect(said()).not.toContain(t.noTalkCard)
  down = false
  act(() => retryIn(page(), t.retry)!.click())
  await until(() => said().includes(t.noTalkCard) && said().includes(t.needs))
  expect(said()).not.toContain(t.card)
})
