// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, beforeEach, expect, it } from 'vitest'
import { dialogButton, startApp, type TestApp, typeInto, until } from '@/test/test-app'
import { attemptOfWork, combinedFixture, preparedFixture, refused, runOfWork, workAnswers, workChangesFixture, workFixture } from '@/test/work-fixtures'

let app: TestApp | undefined
beforeEach(() => { window.localStorage.clear() })
afterEach(() => { app?.unmount(); app = undefined })

const READY = 'POST /api/works/k1/ready'
const yours = () => workFixture({ state: 'open', result: null, result_tree: null, taken_over_at: '2026-12-24T12:00:00Z' })
/** Every check passed on what the agent reported, and the person went on from there. */
const byHand = () => workFixture({ result: 'eeeeeeeeeeee', result_tree: 'tree-2', made_ready: { words: 'Fixed the total', at: '2026-12-24T13:00:00Z' } })
const inHand = (work = yours()) => ({
  ...workAnswers({ work, changes: workChangesFixture({ not_kept: ['shop/.env'] }) }),
  'GET /api/workflows/w1/versions/1/tasks/1': runOfWork(),
})
const text = () => app!.text()
const field = () => document.querySelector<HTMLInputElement>('main input[maxlength]')
const sent = () => app!.calls.filter(call => call === READY).length

async function open(answers: Record<string, unknown> = inHand()) {
  app = await startApp('/projects/p1/works/k1', answers as never)
  await until(() => app!.button('Reject') !== undefined)
}

it('says at every visit that a work is in the person’s hands, and where its files are', async () => {
  await open()
  expect(text()).toContain('This work is in your hands')
  expect(text()).toContain('C:/copies/k1/shop')
  expect(text()).not.toContain('Being worked on')
  expect(app!.button('Take over')).toBeUndefined()
  // A done mark sends on the agent's result, never the person's.
  expect(app!.button('Done, and take it into my folder')).toBeUndefined()
})

it('makes what the person did the result once, names what git leaves out, and calls nothing proven', async () => {
  let work = yours()
  await open({
    ...inHand(), 'GET /api/works/k1': () => Response.json(work), 'GET /api/projects/p1/works': () => Response.json([work]),
    [READY]: () => { work = byHand(); return Response.json({ work, not_taken: ['shop/.env'] }) },
  })
  typeInto(field()!, 'Fixed the total')
  const ready = app!.button('This is ready')!
  act(() => { ready.click(); ready.click() })
  await until(() => app!.button('Accept') !== undefined)
  expect(sent()).toBe(1)
  expect(app!.bodies.find(body => 'words' in (body as object))).toMatchObject({ words: 'Fixed the total' })
  expect(text()).toContain('Fixed the total')
  expect(text()).toContain('.env')
  expect(text()).not.toContain('The checks prove everything that was agreed.')
  expect(document.querySelector('section[aria-label="Proven"]')).toBeNull()
})

it('offers the words of a failed try no more once the person finished the work', async () => {
  const failed = attemptOfWork({ id: 'a2', number: 2, state: 'failed', commit: null, checks: [], addition: 'Settle both versions' })
  await open({ ...inHand(byHand()), 'GET /api/workflows/w1/versions/1/tasks/1': runOfWork({ latest: failed }), 'GET /api/workflows/w1/versions/1/tasks/1/attempts': [failed, attemptOfWork()] })
  await until(() => app!.button('Accept') !== undefined)
  act(() => app!.button('Send back')!.click())
  expect(document.querySelector('textarea')!.value).toBe('')
})

it('keeps the words when saying it is ready fails, and sends the same command again', async () => {
  let down = true
  await open({ ...inHand(), [READY]: () => down
    ? Response.json({ code: 'INTERNAL', message: 'disk full' }, { status: 500 }) : Response.json({ work: byHand(), not_taken: [] }) })
  typeInto(field()!, 'Fixed the total')
  act(() => app!.button('This is ready')!.click())
  await until(() => document.querySelector('main [role="alert"]') !== null)
  expect(field()!.value).toBe('Fixed the total')
  down = false
  act(() => app!.button('This is ready')!.click())
  await until(() => sent() === 2)
  const commands = app!.bodies.filter(body => 'words' in (body as object)).map(body => (body as { command_id: string }).command_id)
  expect(new Set(commands).size).toBe(1)
})

it('says what to do when nothing was changed yet', async () => {
  await open({ ...inHand(), [READY]: refused('empty_result') })
  act(() => app!.button('This is ready')!.click())
  await until(() => document.querySelector('[data-refusal="empty_result"]') !== null)
  expect(app!.button('This is ready')).toBeDefined()
})

it('does not say that the checks ran on files the person made after them', async () => {
  await open({
    ...workAnswers({ work: byHand() }),
    'POST /api/projects/p1/works/prepare': { kind: 'ready', prepared: preparedFixture({ tree: 'tree-2' }) },
  })
  act(() => app!.button('Accept')!.click())
  await until(() => dialogButton('Accept') !== undefined)
  const dialog = document.querySelector('[role="dialog"]')!.textContent
  expect(dialog).not.toContain('the same files its checks ran on')
  expect(dialog).toContain('its checks run first')
})

const passedTogether = (at: string) => {
  const run = combinedFixture({ started_at: at, finished_at: at })
  return { ...run, checks: run.checks.map(check => ({ ...check, outcome: 'passed', exit_code: 0 })) }
}
const applied = () => ({ ...byHand(), state: 'applied', applied_commit: 'ffffffffffff' }) as ReturnType<typeof byHand>

it('believes the checks that ran on the person’s own result when it came in', async () => {
  app = await startApp('/projects/p1/works/k1', {
    ...workAnswers({ work: applied() }), 'GET /api/works/k1/combined-checks': passedTogether('2026-12-24T13:05:00Z'),
  })
  await until(() => document.querySelector('section[aria-label="Proven"]') !== null)
  expect(document.querySelector('section[aria-label="Look at these first"]')).toBeNull()
})

it('does not believe checks that ran before the person made this result', async () => {
  app = await startApp('/projects/p1/works/k1', {
    ...workAnswers({ work: byHand() }), 'GET /api/works/k1/combined-checks': passedTogether('2026-12-24T12:30:00Z'),
  })
  await until(() => document.querySelector('section[aria-label="Look at these first"]') !== null)
  expect(document.querySelector('section[aria-label="Proven"]')).toBeNull()
})

it('says of a try that never reported that its checks did not run, not that they are still going', async () => {
  const failed = { state: 'failed', commit: null }
  await open({
    ...workAnswers({ work: workFixture({ state: 'ready', result: 'eeeeeeeeeeee', made_ready: { words: '', at: '2026-12-24T13:00:00Z' } }), attempt: failed }),
    'GET /api/attempts/a1/checks': { ...(workAnswers()['GET /api/attempts/a1/checks'] as object), checks: [], confirmation: { state: 'waiting', waiting_for: null, head: null } },
    'GET /api/workflows/w1/versions/1/tasks/1': runOfWork({}, failed),
    'GET /api/workflows/w1/versions/1/tasks/1/attempts': [attemptOfWork(failed)],
  })
  await until(() => document.querySelector('section[aria-label="Look at these first"]') !== null)
  expect(text()).toContain('Its check did not run')
  expect(text()).not.toContain('Its check has not finished')
})
