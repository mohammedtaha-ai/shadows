// @vitest-environment happy-dom
//
// The message box while the agent works: adding for the next step, stopping, taking a waiting message back.

import { act } from 'react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { runningOperation } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type Answer, type TestApp, startApp, typeInto, until } from '@/test/test-app'

let open: TestApp | null = null
afterEach(() => {
  open?.unmount()
  open = null
  localStorage.clear()
})

const ADD = 'Add for the next step'
const QUEUE = 'POST /api/threads/t1/queue'
const TAKE = 'DELETE /api/threads/t1/queue/q1'
const message = { id: 'q1', thread_id: 't1', position: 1, prompt: 'And the tests too', model: 'fake-large', mode: 'acceptEdits',
  effort: 'high', focus: null, plan: null, last_error: null, created_at: 'x' }

async function start(routes: Record<string, Answer> = {}) {
  open = await startApp('/projects/p1/threads/t1', {
    ...answers({ operations: [runningOperation()] }),
    'GET /api/threads/t1/queue': [],
    [QUEUE]: () => Response.json({ status: 'waiting', message }, { status: 202 }),
    ...routes,
  })
  await until(() => open?.button('Stop') !== undefined && open.button('fake-large') !== undefined)
  return open
}

const box = () => document.querySelector<HTMLTextAreaElement>('[data-composer-input] textarea')!
const count = (app: TestApp, call: string) => app.calls.filter(made => made === call).length

describe('while the agent works', () => {
  it('a visible button adds the words for the next step, once, and names its key', async () => {
    const app = await start()
    expect(app.button(ADD)?.disabled).toBe(true)
    expect(app.text()).toContain('Enter')
    typeInto(box(), 'One more thing')
    await until(() => app.button(ADD)?.disabled === false)
    await act(async () => { app.button(ADD)?.click(); app.button(ADD)?.click() })
    await until(() => box().value === '')
    expect(count(app, QUEUE)).toBe(1)
    expect(app.calls.some(call => call.includes('/stop'))).toBe(false)
  })

  it('Stop stands apart, never in the last place, where Send was', async () => {
    const app = await start()
    const inBox = [...box().closest('[data-composer-input]')!.querySelectorAll('button')]
    expect(inBox.at(-1)).toBe(app.button(ADD))
    expect(inBox.indexOf(app.button('Stop')!)).toBeLessThan(inBox.length - 1)
  })
})

describe('a waiting message', () => {
  const waiting = () => {
    let there = true
    return {
      'GET /api/threads/t1/queue': () => Response.json(there ? [message] : []),
      [TAKE]: () => {
        there = false
        return new Response(null, { status: 204 })
      },
    }
  }

  it('comes back into the box to be edited, under what is there, and waits no more', async () => {
    const app = await start(waiting())
    await until(() => app.button('Edit') !== undefined)
    typeInto(box(), 'First this')
    await act(async () => { app.button('Edit')?.click(); app.button('Edit')?.click() })
    await until(() => box().value.includes('And the tests too'))
    expect(box().value.startsWith('First this')).toBe(true)
    expect(document.activeElement).toBe(box())
    expect(count(app, TAKE)).toBe(1)
    await until(() => app.button('Edit') === undefined)
  })

  it('stays where it is when Core did not give it back', async () => {
    const app = await start({ ...waiting(), [TAKE]: () => Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'the disk is full' }, { status: 503 }) })
    await until(() => app.button('Edit') !== undefined)
    await act(async () => app.button('Edit')?.click())
    await until(() => app.text().includes('the disk is full'))
    expect(box().value).toBe('')
    expect(app.text()).toContain('And the tests too')
  })

  it('brings its pictures back too, and stays when one cannot be read', async () => {
    let readable = false
    vi.spyOn(URL, 'createObjectURL').mockReturnValue('blob:fixture-preview')
    const app = await start({ ...waiting(), 'GET /api/threads/t1/queue': [{ ...message, attachments: ['image-1'] }],
      'GET /api/threads/t1/attachments/image-1': () => readable ? new Response(new Blob(['x'], { type: 'image/png' })) : new Response('gone', { status: 404 }),
    })
    await until(() => app.button('Edit') !== undefined)
    await act(async () => app.button('Edit')?.click())
    await until(() => app.text().includes('picture could not be read'))
    expect(count(app, TAKE)).toBe(0)
    readable = true
    await act(async () => app.button('Edit')?.click())
    await until(() => count(app, TAKE) === 1 && box().value === 'And the tests too')
    // It is on its way to Core again, as a picture the person has just added.
    await until(() => document.querySelector('[aria-label="Images"] > li') !== null)
  })
})
