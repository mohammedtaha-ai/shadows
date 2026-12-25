// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { dialogButton, startApp, type TestApp, typeInto, until } from '@/test/test-app'
import { attemptOfWork, workAnswers } from '@/test/work-fixtures'

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined })

const page = '/projects/p1/workflows/w1/versions/1/tasks/1'
const inForce = { mode: 'isolated', from: 'project', stricter_because: null, grant: null }
const modes = (direct: unknown[] = []) => ({
  in_force: inForce, set: 'isolated', roles: [{ role: 'executor', set: null, in_force: inForce }], policy: { kind: 'none' }, copies: [], direct,
})
const run = (over: Record<string, unknown> = {}) => ({
  latest: null, done: false, done_reason: null, done_by: null, stands_over: null, no_longer_holds: false, needs: [], author_waiting: false,
  executor: { harness: 'codex', model: 'fake-large', effort: null, chosen_by: 'person', chosen_at: '2026-12-24T10:00:00Z' },
  confirmation: null, closing: null, start: { allowed: true, code: null, reason: null, clash: [] }, ...over,
})
const table = (over: Record<string, unknown> = {}) => ({
  ...workAnswers(), 'GET /api/projects/p1/work-modes': modes(), 'GET /api/workflows/w1/versions/1/tasks/1': run(), ...over,
})
const where = () => [...document.querySelectorAll('[data-where]')].map(line => line.textContent)

it('says before the start where its agent will write, and where that was set', async () => {
  app = await startApp(page, table())
  await until(() => where().length > 0)
  expect(where()[0]).toContain('When it starts next:Separate files')
  expect(where()[0]).toContain('From this project’s setting')
})

it('leads from a finished attempt to its own files, and does not call an older one separate', async () => {
  const done = { done: true, start: { allowed: false, code: 'task_done', reason: 'done', clash: [] } }
  app = await startApp(page, table({ 'GET /api/workflows/w1/versions/1/tasks/1': run({ ...done, latest: attemptOfWork() }) }))
  await until(() => where().length > 0)
  expect(document.querySelector('[data-where] a')!.getAttribute('href')).toBe('/projects/p1/works/k1')
  app.unmount()
  const older = attemptOfWork({ mode: 'direct', mode_from: null, workspace_id: null })
  app = await startApp(page, table({ 'GET /api/workflows/w1/versions/1/tasks/1': run({ ...done, latest: older }) }))
  await until(() => where().length > 0)
  expect(where()[0]).toContain('In your folder')
})

it('lets one agent write in the folder only after its paths and its end were shown, once', async () => {
  let given = false
  app = await startApp(page, table({
    'GET /api/projects/p1/work-modes': () => Response.json(modes(given ? [{
      id: 'g1', project_id: 'p1', owner: { kind: 'task', workflow_id: 'w1', version: 1, task: 1 }, agent: 'Codex', paths: ['orders.ts'], ends_at: null,
      granted_at: '2026-12-24T10:00:00Z', ended_at: null,
    }] : [])),
    'POST /api/projects/p1/direct-grants': () => { given = true; return Response.json({ id: 'g1' }) },
  }))
  await until(() => app!.button('Let it write in your folder…') !== undefined)
  act(() => app!.button('Let it write in your folder…')!.click())
  await until(() => dialogButton('Let it write in my folder') !== undefined)
  const dialog = document.querySelector('[role="dialog"]')!
  expect(dialog.textContent).toContain('Codex')
  expect(dialogButton('Let it write in my folder')!.disabled).toBe(true)
  typeInto(dialog.querySelector('textarea')!, 'orders.ts')
  await until(() => !dialogButton('Let it write in my folder')!.disabled)
  const give = dialogButton('Let it write in my folder')!
  act(() => { give.click(); give.click() })
  await until(() => where()[0]?.includes('by your permission until this work ends') === true)
  expect(app.calls.filter(call => call === 'POST /api/projects/p1/direct-grants')).toHaveLength(1)
  expect(app.bodies.find(body => 'paths' in (body as object))).toMatchObject({ agent: 'Codex', paths: ['orders.ts'], ends_at: null,
    owner: { kind: 'task', workflow_id: 'w1', version: 1, task: 1 } })
})
