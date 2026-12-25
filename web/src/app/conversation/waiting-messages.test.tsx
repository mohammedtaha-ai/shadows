// @vitest-environment happy-dom
//

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { runningOperation } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type TestApp, startApp, typeInto, until } from '@/test/test-app'

const waiting = {
  id: 'q1',
  thread_id: 't1',
  position: 1,
  prompt: 'And the tests too',
  model: 'fake-small',
  mode: 'acceptEdits',
  effort: 'high',
  focus: null,
  plan: null,
  last_error: null,
  created_at: 'x',
}

const DAEMON = {
  ...answers({ operations: [runningOperation()] }),
  'GET /api/threads/t1/queue': [waiting],
  'POST /api/threads/t1/queue': () =>
    Response.json({ status: 'waiting', message: { ...waiting, id: 'q2' } }, { status: 202 }),
  'POST /api/threads/t1/queue/q1/send-now': () =>
    Response.json({ status: 'steered', entry_id: 'e9' }, { status: 202 }),
  'DELETE /api/threads/t1/queue/q1': () => new Response(null, { status: 204 }),
}

let app: TestApp | null = null
afterEach(() => {
  app?.unmount()
  app = null
})

it('a_waiting_agent_reply_uses_the_reply_title', async () => {
  const a = (app = await startApp('/projects/p1/threads/t1', {
    ...DAEMON,
    'GET /api/threads/t1/queue': [{ ...waiting, notice: { executor: 'executor-thread', card: {
      workflow_id: 'w1', version: 1, task: 2, title: 'Count', attempt_id: 'a1',
      message: 'Why?', reply: 'The saved reply', reason: null,
    } } }],
  }))
  await until(() => a.text().includes('Reply from task agent · T2'))
  expect(a.text()).not.toContain('attempt undefined')
})

it('says that the waiting messages could not be read, and shows them once they are', async () => {
  let broken = true
  const a = (app = await startApp('/projects/p1/threads/t1', {
    ...DAEMON,
    'GET /api/threads/t1/queue': () => broken
      ? Response.json({ error: { code: 'INTERNAL', message: 'broken' } }, { status: 500 }) : Response.json([waiting]),
  }))
  await until(() => a.text().includes('Whether messages are waiting to be sent here could not be read.'))
  broken = false
  await act(async () => a.button('Retry')?.click())
  await until(() => a.text().includes('And the tests too'))
  expect(a.text()).not.toContain('could not be read')
})

it('queues on Enter while a turn runs, and offers Send now and Remove', async () => {
  const a = (app = await startApp('/projects/p1/threads/t1', DAEMON))
  await until(() => a.button('Stop') !== undefined)
  await until(() => a.text().includes('And the tests too'))
  expect(a.text()).toContain('Waiting')

  const box = a.container.querySelector('textarea')
  if (box === null) throw new Error('the composer is not enabled while a turn runs')
  await until(() => a.calls.includes('POST /api/threads/t1/session'))
  await act(async () => {
    typeInto(box, 'One more thing')
  })
  await act(async () => {
    box.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))
  })
  await until(() => a.calls.includes('POST /api/threads/t1/queue'))

  await act(async () => a.button('Send now')?.click())
  await until(() => a.calls.includes('POST /api/threads/t1/queue/q1/send-now'))

  await act(async () => a.button('Remove')?.click())
  await until(() => a.calls.includes('DELETE /api/threads/t1/queue/q1'))
})

it('a_waiting_notice_is_not_drawn_as_the_persons_message', async () => {
  const noticeRow = {
    ...waiting,
    id: 'q0',
    position: 0,
    prompt: '[Shadows] the model text',
    notice: {
      executor: 'x1',
      card: {
        workflow_id: 'w1', version: 1, task: 2, title: 'Login', attempt: 3, attempt_id: 'a3',
        model: 'sonnet', outcome: 'committed', commit: null, report: null, reason: null, last_addition: false,
      },
    },
  }
  const a = (app = await startApp('/projects/p1/threads/t1', {
    ...DAEMON,
    'GET /api/threads/t1/queue': [noticeRow, waiting],
  }))
  await until(() => a.text().includes('And the tests too'))
  const [notice, person] = [...a.container.querySelectorAll('ul[aria-label="Waiting messages"] > li')]
  expect(notice?.textContent).toContain('Executor (sonnet) · T2 · attempt 3 committed')
  expect(notice?.textContent).toContain('Waiting for the Planner')
  expect(notice?.textContent).not.toContain('the model text')
  const names = (row: Element | undefined) => [...(row?.querySelectorAll('button') ?? [])].map((b) => b.textContent)
  expect(names(notice)).toEqual(['Send now'])
  expect(names(person)).toEqual(['Send now', 'Edit', 'Remove'])
})

it('a waiting message image opens large and has no remove button on it', async () => {
  const a = app = await startApp('/projects/p1/threads/t1', {
    ...DAEMON,
    'GET /api/threads/t1/queue': [{ ...waiting, attachments: ['image-1'] }],
  })
  await until(() => a.button('View Queued image') !== undefined)
  const row = a.container.querySelector('ul[aria-label="Waiting messages"] > li')
  const names = [...row!.querySelectorAll('button')].map(b => b.getAttribute('aria-label') ?? b.textContent)
  expect(names).toEqual(['View Queued image', 'Send now', 'Edit', 'Remove'])
  act(() => a.button('View Queued image')!.click())
  await until(() => document.body.querySelector('[role="dialog"] img[alt="Queued image"]') !== null)
})

it.each(['Send now', 'Remove'])('%s pressed twice at once asks once', async name => {
  const a = app = await startApp('/projects/p1/threads/t1', DAEMON)
  await until(() => a.button(name) !== undefined)
  const asked = () => a.calls.filter(call => call.includes('/queue/q1'))
  const button = a.button(name)!
  await act(async () => { button.click(); button.click() })
  await until(() => asked().length > 0 && a.button(name)?.disabled === false)
  expect(asked()).toHaveLength(1)
  // The next press is a new one.
  await act(async () => a.button(name)!.click())
  await until(() => asked().length === 2)
})

it('Enter pressed twice at once queues one message', async () => {
  const a = app = await startApp('/projects/p1/threads/t1', DAEMON)
  await until(() => a.button('fake-large') !== undefined && a.button('Stop') !== undefined)
  const box = a.container.querySelector<HTMLTextAreaElement>('main textarea')!
  await act(async () => typeInto(box, 'One more thing'))
  await act(async () => {
    for (let i = 0; i < 2; i += 1) box.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))
  })
  await until(() => box.value === '')
  expect(a.calls.filter(call => call === 'POST /api/threads/t1/queue')).toHaveLength(1)
})

it('Remove keeps its command until it is known to have worked', async () => {
  const commands: (string | null)[] = []
  const a = app = await startApp('/projects/p1/threads/t1', {
    ...DAEMON,
    'DELETE /api/threads/t1/queue/q1': (request: Request) => {
      commands.push(new URL(request.url).searchParams.get('command_id'))
      return Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'database is locked' }, { status: 500 })
    },
  })
  await until(() => a.button('Remove') !== undefined)
  await act(async () => a.button('Remove')!.click())
  await until(() => commands.length === 1 && a.button('Remove')?.disabled === false)
  await act(async () => a.button('Remove')!.click())
  await until(() => commands.length === 2)
  expect(commands[1]).toBe(commands[0])
})

it.each(['INVALID_COMMAND', 'COMMAND_CONFLICT'] as const)('Send now preserves queued images and retries %s with the correct command', async code => {
  const requests: { command_id: string }[] = []
  const a = app = await startApp('/projects/p1/threads/t1', {
    ...DAEMON,
    'GET /api/threads/t1/queue': [{ ...waiting, attachments: ['image-1', 'image-2'] }],
    'POST /api/threads/t1/queue/q1/send-now': async (request: Request) => {
      requests.push(await request.json() as { command_id: string })
      return requests.length === 1 ? Response.json({ code, message: 'Core refused Send now' }, { status: 409 })
        : Response.json({ status: 'steered', entry_id: 'e9' }, { status: 202 })
    },
  })
  await until(() => a.button('Send now') !== undefined)
  act(() => a.button('Send now')!.click())
  await until(() => a.text().includes('Core refused Send now') && a.button('Send now')?.disabled === false)
  expect(a.container.querySelectorAll('img[alt="Queued image"][crossorigin="anonymous"]')).toHaveLength(2)
  act(() => a.button('Send now')!.click())
  await until(() => requests.length === 2)
  if (code === 'COMMAND_CONFLICT') expect(requests[1]?.command_id).not.toBe(requests[0]?.command_id)
  else expect(requests[1]).toEqual(requests[0])
})
