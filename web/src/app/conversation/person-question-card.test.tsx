// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { answers } from '@/test/fake-daemon'
import { agentEntry, entryOfKind, userEntry } from '@/test/contract-fixtures'
import { startApp, until, type TestApp, type Answer } from '@/test/test-app'

const card = (chosen: number | null, threadId?: string) => ({
  question_id: 'q1', ...(threadId === undefined ? {} : { thread_id: threadId }),
  question: 'Which database?', options: [{ label: 'SQLite' }, { label: 'Postgres' }], chosen,
})
const asked = (chosen: number | null = null, threadId: string | undefined = 't1') =>
  ({ ...entryOfKind('q-entry', 'PersonQuestion', 'Which database?'), card: card(chosen, threadId) })
const answerRoute = 'POST /api/threads/t1/questions/q1/answer'
let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null })
async function open(entry: ReturnType<typeof asked>, overrides: Record<string, Answer> = {}) {
  // One app at a time: a second one would find the first one's text and buttons.
  app?.unmount()
  const a = app = await startApp('/projects/p1/threads/t1', { ...answers(), 'GET /api/threads/t1/entries': [entry], ...overrides })
  await until(() => a.text().includes('Which database?'))
  return a
}

it('renders_the_planners_options', async () => {
  const a = await open(asked())
  expect(a.button('SQLite')).toBeDefined()
  expect(a.button('Postgres')).toBeDefined()
})

it('a_click_answers_once', async () => {
  let chosen: number | null = null
  const a = await open(asked(), {
    'GET /api/threads/t1/entries': () => Response.json([asked(chosen)]),
    [answerRoute]: () => { chosen = 1; return Response.json({ id: 'm1' }, { status: 202 }) },
  })
  act(() => { a.button('Postgres')!.click(); a.button('Postgres')!.click() })
  await until(() => a.button('Postgres') === undefined && a.text().includes('You chose: Postgres'))
  expect(a.calls.filter(call => call === answerRoute)).toHaveLength(1)
  expect(a.bodies.at(-1)).toEqual({ command_id: expect.any(String), option: 1 })
  expect(a.button('SQLite')).toBeUndefined()
})

it('an_answered_question_has_no_buttons', async () => {
  const a = await open(asked(0))
  expect(a.text()).toContain('You chose: SQLite')
  expect(a.button('SQLite')).toBeUndefined()
  expect(a.button('Postgres')).toBeUndefined()
  const conflicted = await open(asked(), { [answerRoute]: () => Response.json({ code: 'COMMAND_CONFLICT', message: 'answered' }, { status: 409 }) })
  act(() => conflicted.button('SQLite')!.click())
  await until(() => conflicted.calls.includes(answerRoute) && conflicted.button('Postgres') === undefined)
})

it('a_forked_question_has_no_buttons', async () => {
  const a = await open(asked(null, 't0'))
  expect(a.button('SQLite')).toBeUndefined()
  expect(a.button('Postgres')).toBeUndefined()
  expect(a.text()).toContain('SQLite')
  expect(a.text()).toContain('Postgres')
  expect(a.calls).not.toContain(answerRoute)
  // A card written before it named its thread learns it from the route's refusal.
  const unnamed = await open(asked(null, undefined), { [answerRoute]: () => Response.json({ code: 'INVALID_COMMAND', message: 'asked in another conversation' }, { status: 422 }) })
  act(() => unnamed.button('SQLite')!.click())
  await until(() => unnamed.calls.includes(answerRoute) && unnamed.button('SQLite') === undefined)
  expect(unnamed.text()).toContain('Postgres')
})

it('a_question_stays_beside_the_message_box_until_the_person_answers', async () => {
  const dock = (a: TestApp) => a.button('SQLite')
  const long = { ...agentEntry('a1', 'A long explanation'), ordinal: 2 }
  const a = await open(asked(), { 'GET /api/threads/t1/entries': [{ ...asked(), ordinal: 1 }, long] })
  await until(() => a.text().includes('A long explanation'))
  expect(a.text().indexOf('Which database?')).toBeGreaterThan(a.text().indexOf('A long explanation'))
  expect(a.text().split('Which database?')).toHaveLength(2)
  // Answered in the person's own words, it is only a line of the conversation.
  const typed = await open(asked(), { 'GET /api/threads/t1/entries': [{ ...asked(), ordinal: 1 }, long, { ...userEntry('u1', 'Use files'), ordinal: 3 }] })
  await until(() => typed.text().includes('Use files'))
  expect(dock(typed)).toBeUndefined()
  // A click on one question leaves the next one asking.
  const first = { ...asked(1), id: 'q0', ordinal: 1, card: { ...card(1, 't1'), question_id: 'q0', question: 'Which cache?' } }
  const next = await open(asked(), { 'GET /api/threads/t1/entries': [first, { ...asked(), ordinal: 2 }, { ...userEntry('u1', 'Answer to "Which cache?": Postgres'), ordinal: 3 }] })
  await until(() => dock(next) !== undefined)
})
