// @vitest-environment happy-dom
//
// Where the keyboard is after a control that was pressed has gone: in the message box,
// or on the control again when its request failed, and never taken from where the person put it.

import { act } from 'react'
import { afterEach, describe, expect, it } from 'vitest'
import { entryOfKind, runningOperation, threadFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { loadTestRouter } from '@/test/load-router'
import { type Answer, type TestApp, startApp, typeInto, until } from '@/test/test-app'

let open: TestApp | null = null
afterEach(() => {
  open?.unmount()
  open = null
  localStorage.clear()
})

const box = () => document.querySelector<HTMLTextAreaElement>('[data-composer-input] textarea')
const inBox = () => box() !== null && document.activeElement === box()
/** Lets every pending request, render and animation frame pass. */
const settle = () => act(async () => { await new Promise(resolve => setTimeout(resolve, 60)) })

/** Leaves the keyboard on nothing. A browser does so by itself to a control it disables; this DOM does not. */
function nowhere() {
  const passing = document.createElement('input')
  document.body.append(passing)
  act(() => passing.focus())
  passing.remove()
  expect(document.activeElement).toBe(document.body)
}

/** Presses it the way the keyboard does: it has the focus first. */
async function press(button: HTMLButtonElement) {
  await act(async () => {
    button.focus()
    button.click()
  })
}

/** An answer the test lets go by hand, so the page draws the wait a real request has. */
function held(answer: () => Response): { answer: Answer; release: () => Promise<void> } {
  let go: (response: Response) => void = () => {}
  return {
    answer: () => new Promise<Response>(resolve => { go = resolve }),
    release: () => act(async () => go(answer())),
  }
}

async function start(url: string, routes: Record<string, Answer>): Promise<TestApp> {
  open = await startApp(url, routes)
  await until(() => box() !== null)
  return open
}

describe('the first message of a new conversation', () => {
  const turn = held(() => Response.json({ operation_id: 'op1' }, { status: 202 }))
  const sent = async () => {
    const app = await start('/projects/p1/new', {
      ...answers(),
      'POST /api/projects/p1/threads': () => Response.json(threadFixture, { status: 201 }),
      'POST /api/threads/t1/turns': turn.answer,
    })
    typeInto(box()!, 'Plan the thing')
    await until(() => app.button('Send')?.disabled === false)
    await press(app.button('Send')!)
    await until(() => app.calls.includes('POST /api/threads/t1/turns'))
    return app
  }

  it('leaves the keyboard in the message box of the conversation it opened', async () => {
    const app = await sent()
    await turn.release()
    await until(() => app.path() === '/projects/p1/threads/t1' && inBox())
  })

  it('takes it from nothing the person moved to meanwhile', async () => {
    const app = await sent()
    const elsewhere = app.button('Account menu')!
    act(() => elsewhere.focus())
    await turn.release()
    await until(() => app.path() === '/projects/p1/threads/t1' && box() !== null)
    await settle()
    expect(document.activeElement).toBe(elsewhere)
  })
})

describe('Stop', () => {
  const running = async (stop: Answer = Response.json(runningOperation())) => {
    const app = await start('/projects/p1/threads/t1', {
      ...answers({ operations: [runningOperation()] }), 'POST /api/operations/op1/stop': stop,
    })
    await until(() => app.button('Stop') !== undefined)
    return app
  }
  const end = async (app: TestApp) => {
    const stream = app.sources.findLast(source => source.param('thread_id') === 't1')!
    await act(async () => {
      stream.caughtUp(1)
      stream.durable(2, 'OperationCancelled', 'op1', { status_kind: 'Cancelled', cancel_requested: true })
    })
    await until(() => app.button('Send') !== undefined)
  }

  it('leaves the keyboard in the message box once the turn has ended', async () => {
    const app = await running(() => Response.json(runningOperation()))
    await press(app.button('Stop')!)
    await until(() => app.button('Stopping…')?.disabled === false)
    await end(app)
    await until(inBox)
  })

  it('takes it from nothing the person moved to meanwhile', async () => {
    const app = await running(() => Response.json(runningOperation()))
    await press(app.button('Stop')!)
    const elsewhere = app.button('Account menu')!
    act(() => elsewhere.focus())
    await end(app)
    await settle()
    expect(document.activeElement).toBe(elsewhere)
  })

  it('nor does a turn that ends by itself call the keyboard to the box', async () => {
    const app = await running()
    nowhere()
    await end(app)
    await settle()
    expect(inBox()).toBe(false)
  })
})

describe('an answered permission', () => {
  const options = [{ option_id: 'allow', name: 'Allow once', kind: 'allow_once' }, { option_id: 'reject', name: 'Reject', kind: 'reject_once' }]
  const asked = { ...entryOfKind('permission1', 'PermissionAsked', 'Run a command'), card: { request_id: 'r1', options } }
  const request = { request_id: 'r1', thread_id: 't1', agent: 'work', title: 'Run a command', options, asked_at: '2026-11-01T12:00:00Z' }
  const answering = async (answer: ReturnType<typeof held>) => {
    let waiting = true
    const app = await start('/projects/p1/threads/t1', {
      ...answers({ entries: [asked] }),
      'GET /api/aylul/permissions': () => Response.json(waiting ? [request] : []),
      'POST /api/threads/t1/session/permissions/r1': answer.answer,
    })
    await until(() => allow() !== undefined)
    await press(allow()!)
    await until(() => allow()?.disabled === true)
    return { app, gone: () => { waiting = false } }
  }
  const allow = () => [...document.querySelectorAll('button')].find(button => button.textContent?.includes('Allow once'))

  it('leaves the keyboard in the message box', async () => {
    const answer = held(() => Response.json({ request_id: 'r1', option_id: 'allow' }))
    const { gone } = await answering(answer)
    gone()
    await answer.release()
    await until(() => allow() === undefined && inBox())
  })

  it('gives it back to the pressed choice when the answer failed', async () => {
    const answer = held(() => Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'Answer failed.' }, { status: 503 }))
    await answering(answer)
    nowhere()
    await answer.release()
    await until(() => allow()?.disabled === false && document.activeElement === allow())
  })
})

describe('an answered question', () => {
  const question = {
    ...entryOfKind('q-entry', 'PersonQuestion', 'Which database?'),
    card: { question_id: 'q1', thread_id: 't1', question: 'Which database?', options: [{ label: 'SQLite' }, { label: 'Postgres' }], chosen: null },
  }

  it('leaves the keyboard in the message box', async () => {
    const answer = held(() => Response.json({ id: 'm1' }, { status: 202 }))
    const app = await start('/projects/p1/threads/t1', {
      ...answers({ entries: [question] }), 'POST /api/threads/t1/questions/q1/answer': answer.answer,
    })
    await until(() => app.button('SQLite') !== undefined)
    await press(app.button('SQLite')!)
    await until(() => app.button('SQLite')?.disabled === true)
    await answer.release()
    await until(() => app.button('SQLite') === undefined && inBox())
  })
})

describe('Send, pressed as a button', () => {
  it('leaves the keyboard in the message box', async () => {
    const turn = held(() => Response.json({ operation_id: 'op1' }, { status: 202 }))
    const app = await start('/projects/p1/threads/t1', { ...answers(), 'POST /api/threads/t1/turns': turn.answer })
    await until(() => app.calls.includes('POST /api/threads/t1/session'))
    typeInto(box()!, 'Plan the thing')
    await until(() => app.button('Send')?.disabled === false)
    await press(app.button('Send')!)
    await until(() => app.calls.includes('POST /api/threads/t1/turns'))
    await turn.release()
    await until(inBox)
  })
})

it('a link that opens a conversation leaves the keyboard where it was', async () => {
  const app = await start('/projects/p1/new', answers())
  nowhere()
  const router = await loadTestRouter()
  await act(() => router.navigate({ to: '/projects/p1/threads/t1' as never }))
  await until(() => app.path() === '/projects/p1/threads/t1' && box() !== null)
  await settle()
  expect(inBox()).toBe(false)
})
