// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, beforeEach, expect, it } from 'vitest'
import { dialogButton, startApp, type TestApp, typeInto, until } from '@/test/test-app'
import { checkFixture, checksOfWork, preparedFixture, refused, runOfWork, unjudgedAnswers, workAnswers, workFixture } from '@/test/work-fixtures'

let app: TestApp | undefined
beforeEach(() => { window.localStorage.clear() })
afterEach(() => { app?.unmount(); app = undefined })

const BOTH = 'Done, and take it into my folder'
const DONE_ONLY = 'Done, but not into my folder yet'
const DONE = 'PUT /api/workflows/w1/versions/1/tasks/1/done'
const dialog = () => document.querySelector('[role="dialog"]')
const press = (name: string) => act(() => { (dialog() === null ? app!.button(name) : dialogButton(name))!.click() })
const sent = (path: string) => app!.calls.filter(call => call === path).length

async function open(answers: ReturnType<typeof unjudgedAnswers>) {
  app = await startApp('/projects/p1/works/k1', answers)
  await until(() => app!.button('Reject') !== undefined && app!.button(BOTH)?.disabled !== true)
}

it('takes a committed attempt nobody judged into the folder in one visit: marked done, then shown, then moved', async () => {
  await open({ ...unjudgedAnswers(), 'POST /api/works/accept': { kind: 'applied', commit: 'cccccccccccc', works: ['k1'] } })
  expect(app!.text()).toContain('The checks prove everything that was agreed.')
  expect(app!.text()).not.toContain('Work is still going on')
  expect(app!.text()).toContain('orders.ts')
  press(BOTH)
  await until(() => dialogButton('Accept') !== undefined)
  expect(dialog()!.textContent).toContain('The task is marked done')
  expect(app!.calls.indexOf(DONE)).toBeLessThan(app!.calls.indexOf('POST /api/projects/p1/works/prepare'))
  expect(sent('POST /api/works/accept')).toBe(0)
  press('Accept')
  await until(() => dialog() === null)
  expect(sent(DONE)).toBe(1)
  expect(sent('POST /api/works/accept')).toBe(1)
})

it('says that the task is done and its files still wait when the second step fails, and offers that step again', async () => {
  let fails = true
  await open({ ...unjudgedAnswers(), 'POST /api/projects/p1/works/prepare': () => {
    if (fails) return Response.json({ code: 'INTERNAL', message: 'disk full' }, { status: 500 })
    return Response.json({ kind: 'ready', prepared: preparedFixture() })
  } })
  press(BOTH)
  await until(() => dialogButton('Try again') !== undefined)
  press('Close')
  await until(() => dialog() === null)
  expect(app!.text()).toContain('The task is marked done. Its files are not in your folder yet.')
  fails = false
  press('Accept')
  await until(() => dialogButton('Accept') !== undefined)
  expect(sent(DONE)).toBe(1)
})

it('waits for what the checks say before a result can be marked done', async () => {
  let answer: (response: Response) => void = () => {}
  const answers = unjudgedAnswers()
  app = await startApp('/projects/p1/works/k1', { ...answers, 'GET /api/attempts/a1/checks': () => new Promise<Response>(resolve => { answer = resolve }) })
  await until(() => app!.button(BOTH) !== undefined)
  expect(app.button(BOTH)!.disabled).toBe(true)
  await act(async () => answer(Response.json(answers['GET /api/attempts/a1/checks'])))
  await until(() => !app!.button(BOTH)!.disabled)
})

it('leaves the files out when the person says so, and keeps the way in', async () => {
  await open(unjudgedAnswers())
  press(DONE_ONLY)
  await until(() => app!.button('Accept') !== undefined)
  expect(dialog()).toBeNull()
  expect(sent('POST /api/projects/p1/works/prepare')).toBe(0)
  expect(app!.text()).toContain('Its files are not in your folder yet.')
})

it.each([
  ['a check failed', checksOfWork('not_passed', checkFixture('c1'), checkFixture('c2', { outcome: 'failed', exit_code: 1 }))],
  ['a check passed and proved nothing', checksOfWork('partly_proved', checkFixture('c1'), checkFixture('c2', { proved_nothing: true }))],
])('asks before it marks done a result its checks do not all speak for, and sends the reason: %s', async (_, checks) => {
  await open(unjudgedAnswers({ checks }))
  press(BOTH)
  await until(() => dialog() !== null)
  expect(sent(DONE)).toBe(0)
  // Core takes no done mark over it without one.
  expect(dialogButton('Mark it done')!.disabled).toBe(true)
  typeInto(dialog()!.querySelector('input')!, 'The check is out of date')
  press('Mark it done')
  await until(() => sent(DONE) === 1)
  expect(app!.bodies.find(body => 'done' in (body as object))).toMatchObject({ done: true, reason: 'The check is out of date' })
  await until(() => dialog()?.textContent.includes('orders.ts') === true)
})

it('asks for the reason once Core says that it needs one, and never calls it optional again', async () => {
  await open({ ...unjudgedAnswers({ checks: checksOfWork('passed', checkFixture('c1')) }),
    [DONE]: () => Response.json({ code: 'checks_not_confirmed', message: 'not checked yet: c2' }, { status: 409 }) })
  press(BOTH)
  await until(() => dialog() !== null)
  press('Mark it done')
  await until(() => sent(DONE) === 1 && dialogButton('Mark it done')?.disabled === true)
  expect(dialog()!.textContent).not.toContain('optional')
  typeInto(dialog()!.querySelector('input')!, 'I ran it by hand')
  press('Mark it done')
  await until(() => sent(DONE) === 2)
  expect(app!.bodies.at(-1)).toMatchObject({ done: true, reason: 'I ran it by hand' })
})

it('keeps the page as it was when marking done is refused, and moves nothing', async () => {
  await open({ ...unjudgedAnswers(), [DONE]: refused('TASK_RUNNING') })
  press(BOTH)
  await until(() => app!.text().includes('TASK_RUNNING'))
  expect(app!.button(BOTH)).toBeDefined()
  expect(sent('POST /api/projects/p1/works/prepare')).toBe(0)
})

it('opens no dialog when the rules let the files in as soon as the task was done', async () => {
  let done = false
  await open({ ...unjudgedAnswers(), 'GET /api/works/k1': () => Response.json(workFixture(done ? { state: 'applied', applied_commit: 'cccccccccccc' } : { state: 'open' })),
    [DONE]: () => { done = true; return Response.json(runOfWork({ done: true })) } })
  press(BOTH)
  await until(() => app!.text().includes('It is in your files.'))
  expect(dialog()).toBeNull()
  expect(app!.text()).not.toContain('not in your folder yet')
})

it('says that nothing came of an attempt that ended without a result, and offers no done mark for it', async () => {
  const stopped = { state: 'interrupted', commit: null }
  await open({
    ...workAnswers({ work: workFixture({ state: 'open', result: null, result_tree: null }), attempt: stopped }),
    'GET /api/workflows/w1/versions/1/tasks/1': runOfWork({}, stopped),
  })
  expect(app!.text()).toContain('Its agent stopped before it had a result.')
  expect(app!.button(BOTH)).toBeUndefined()
})
