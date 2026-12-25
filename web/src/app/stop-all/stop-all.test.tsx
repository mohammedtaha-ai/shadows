// @vitest-environment happy-dom
//
// Stopping everything that works, over the real page of the day: only what the person saw and left chosen is
// asked to stop, once, and each row says what became of it.
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { ProjectExecution } from '@/api/runs'
import type { Operation } from '@/api/threads'
import { projectFixture, runningOperation } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { at, lost, reading, secondsAgo, stands, task, works } from '@/test/standing-fixtures'
import { dialogButton, startApp, until, type Answer, type TestApp } from '@/test/test-app'

const second = { ...projectFixture, id: 'p2', slug: 'second', name: 'Second' }
const began = secondsAgo(300)
const instant = (seconds: number) => new Date(seconds * 1000).toISOString()

const talk = (thread: string, title: string, started_at = began) => works(title, { agent: 'Planner', started_at, at: at({ thread_id: thread }) })
const turn = (thread: string, over: Partial<Operation> = {}): Operation =>
  ({ ...runningOperation(), id: `op-${thread}`, thread_id: thread, created_at: instant(began), started_at: instant(began), finished_at: null, ...over })
const ended = (thread: string, status_kind = 'Cancelled') => turn(thread, { status_kind, finished_at: instant(began + 60) })
const attempt = (state: ProjectExecution['state']): ProjectExecution => ({
  id: 'a1', harness: 'claude-code', model: 'fake-large', number: 1, started_at: instant(began), ended_at: null, state,
  task: 1, task_title: 'Paint', plan_title: 'Plan', thread_id: 'e1', version: 1, workflow_id: 'w1',
})
const refuses = () => Response.json({ code: 'PROCESS_TERMINATION_FAILED', message: 'the tree is still running' }, { status: 500 })

let app: TestApp | null = null
let standing: ReturnType<typeof reading>
afterEach(() => { app?.unmount(); app = null })

async function open(projects: Parameters<typeof reading>[0], overrides: Record<string, Answer>) {
  standing = reading(projects)
  app = await startApp('/today', {
    ...answers(),
    'GET /api/projects': [projectFixture, second],
    'GET /api/projects/p1/executions': [], 'GET /api/projects/p2/executions': [],
    'GET /api/projects/p2/threads': [], 'GET /api/projects/p2/workflows': [],
    'GET /api/standing': () => Response.json(standing),
    ...overrides,
  })
  await until(() => app!.button('Stop all…') !== undefined)
  await begin()
}
async function begin() {
  act(() => app!.button('Stop all…')!.click())
  await until(() => dialog() !== null)
}
/** Something happened in a project: its stream says so, and the reading is asked for again. */
async function reads(projects: Parameters<typeof reading>[0]) {
  standing = reading(projects)
  await act(async () => { app!.sources.find(source => source.url.includes('/projects/p1/events'))!.caughtUp(1) })
}
const dialog = () => document.querySelector<HTMLElement>('[role="dialog"]')
const row = (title: string) => [...dialog()!.querySelectorAll('li')].find(one => one.textContent!.includes(title))
const box = (title: string) => row(title)?.querySelector<HTMLInputElement>('input[type=checkbox]')
const press = (name: string) => act(() => dialogButton(name)!.click())
const stops = () => app!.calls.filter(call => call.endsWith('/stop'))

it('says what became of each, and asks again only for the one that refused', async () => {
  let refusing = true
  await open([
    stands(projectFixture, { working: [talk('t1', 'Count the parts'), works('Paint', { started_at: began, at: task(1) })] }),
    stands(second, { working: [talk('t2', 'List the rooms'), talk('t3', 'Left alone')] }),
  ], {
    'GET /api/projects/p1/executions': [attempt('running')],
    'POST /api/attempts/a1/stop': { ...attempt('stopped'), project_id: 'p1' },
    'GET /api/threads/t1/operations': [turn('t1')],
    'POST /api/operations/op-t1/stop': ended('t1', 'Completed'),
    'GET /api/threads/t2/operations': [turn('t2')],
    'POST /api/operations/op-t2/stop': () => refusing ? refuses() : Response.json(ended('t2')),
  })
  // Nothing is stopped by the key that a dialog answers first.
  await until(() => document.activeElement === dialogButton('Cancel'))
  expect(row('List the rooms')!.textContent).toContain('Second')

  act(() => box('Left alone')!.click())
  press('Stop (3)')
  await until(() => row('List the rooms')!.querySelector('[role="alert"]') !== null)
  expect(row('Paint')!.textContent).toContain('Stopped')
  expect(row('Count the parts')!.textContent).toContain('Had already ended')
  expect(box('Left alone')!.checked).toBe(false)
  expect(stops().sort()).toEqual(['POST /api/attempts/a1/stop', 'POST /api/operations/op-t1/stop', 'POST /api/operations/op-t2/stop'])

  refusing = false
  act(() => [...row('List the rooms')!.querySelectorAll('button')].at(-1)!.click())
  await until(() => row('List the rooms')!.textContent!.includes('Stopped'))
  expect(stops().slice(3)).toEqual(['POST /api/operations/op-t2/stop'])
})

it('sends each stop once, however often it is pressed, and also after the dialog was closed', async () => {
  let answer: (response: Response) => void = () => {}
  await open([stands(projectFixture, { working: [talk('t1', 'Count the parts')] })], {
    'GET /api/threads/t1/operations': [turn('t1')],
    'POST /api/operations/op-t1/stop': () => new Promise<Response>(resolve => { answer = resolve }),
  })
  const stop = dialogButton('Stop (1)')!
  act(() => { stop.click(); stop.click() })
  await until(() => stops().length > 0)
  press('Close')
  await until(() => dialog() === null)
  await begin()
  expect(box('Count the parts')).toBeNull()
  expect(dialogButton('Stop (1)')).toBeUndefined()
  await act(async () => answer(Response.json(ended('t1'))))
  await until(() => row('Count the parts')!.textContent!.includes('Stopped'))
  expect(stops()).toHaveLength(1)
})

it('shows what begins while it is open, and does not stop it unasked', async () => {
  const first = talk('t1', 'Count the parts')
  await open([stands(projectFixture, { working: [first] }), stands(second, { unread: [lost('runs')] })], {
    'GET /api/threads/t1/operations': [turn('t1')], 'POST /api/operations/op-t1/stop': ended('t1'),
  })
  // A part that could not be read may hold something that goes on.
  expect(dialog()!.textContent).toContain('(Second)')
  await reads([stands(projectFixture, { working: [first, talk('t2', 'Began just now', secondsAgo(1))] })])
  await until(() => row('Began just now') !== undefined)
  expect(box('Began just now')!.checked).toBe(false)
  press('Stop (1)')
  await until(() => row('Count the parts')!.textContent!.includes('Stopped'))
  expect(stops()).toEqual(['POST /api/operations/op-t1/stop'])
})

it('leaves alone the turn that took the place of the one it listed', async () => {
  await open([stands(projectFixture, { working: [talk('t1', 'Count the parts')] })], {
    'GET /api/threads/t1/operations': [turn('t1', { id: 'op-next', created_at: instant(began + 200), started_at: instant(began + 200) }), ended('t1', 'Completed')],
  })
  press('Stop (1)')
  await until(() => row('Count the parts')!.textContent!.includes('Had already ended'))
  expect(stops()).toEqual([])
})

it('stops the answer of a task that has committed, and leaves its attempt as it is', async () => {
  await open([stands(projectFixture, { working: [works('Paint', { started_at: began, at: task(1) })] })], {
    'GET /api/projects/p1/executions': [attempt('committed')],
    'GET /api/threads/e1/operations': [turn('e1', { created_at: instant(began + 200) })],
    'POST /api/operations/op-e1/stop': ended('e1'),
  })
  press('Stop (1)')
  await until(() => row('Paint')!.textContent!.includes('Stopped'))
  expect(stops()).toEqual(['POST /api/operations/op-e1/stop'])
})

it('stops the tasks of a project before their Planner, whom each stop tells', async () => {
  let answer: (response: Response) => void = () => {}
  await open([stands(projectFixture, { working: [talk('t1', 'Count the parts'), works('Paint', { started_at: began, at: task(1) })] })], {
    'GET /api/projects/p1/executions': [attempt('running')],
    'POST /api/attempts/a1/stop': () => new Promise<Response>(resolve => { answer = resolve }),
    'GET /api/threads/t1/operations': [turn('t1')], 'POST /api/operations/op-t1/stop': ended('t1'),
  })
  press('Stop (2)')
  await until(() => stops().length > 0)
  await act(async () => { await new Promise(resolve => setTimeout(resolve, 30)) })
  expect(stops()).toEqual(['POST /api/attempts/a1/stop'])
  await act(async () => answer(Response.json(attempt('stopped'))))
  await until(() => stops().length === 2)
})
