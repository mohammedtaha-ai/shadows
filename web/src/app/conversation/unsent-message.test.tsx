// @vitest-environment happy-dom
//
// What an open conversation's box holds unsent, over the real routes: it waits in this browser for
// that conversation alone, is one message however often the person leaves, returns or reloads, and
// goes once sent or cleared. A reload is the app started again over the same storage.

import { act } from 'react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { Person } from '@/api/person'
import { fakeChoices, runningOperation, threadFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { loadTestRouter } from '@/test/load-router'
import { type Answer, type TestApp, choose, dialogButton, startApp, typeInto, until } from '@/test/test-app'

let open: TestApp | null = null
afterEach(() => {
  open?.unmount()
  open = null
  vi.restoreAllMocks()
  localStorage.clear()
  sessionStorage.clear()
})

const TEXT = {
  en: { language: 'en', send: 'Send', first: 'Run the tests', second: 'For the second' },
  ar: { language: 'ar', send: 'إرسال', first: 'شغّل الاختبارات', second: 'هذه للثانية' },
} as const
const refused = () => Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'database is locked' }, { status: 500 })
const accepted = () => Response.json({ operation_id: 'op1' }, { status: 202 })
const box = () => document.querySelector<HTMLTextAreaElement>('main textarea')!
const stored = () => JSON.stringify([{ ...localStorage }, { ...sessionStorage }])
const settle = () => act(async () => { await new Promise(resolve => setTimeout(resolve, 30)) })

interface Sent { command_id: string; prompt?: string; text?: string }

/** Two conversations of one project, the first open, and each message Core was given. */
async function conversations({ start = accepted, table = {}, words = TEXT.en }: {
  start?: () => Response | Promise<Response>
  table?: Record<string, Answer>
  words?: typeof TEXT.en | typeof TEXT.ar
} = {}) {
  const sent: Sent[] = []
  const recorded = (answer: () => Response | Promise<Response>) => async (request: Request) => {
    sent.push(await request.clone().json() as Sent)
    return answer()
  }
  const person: Person = { name: null, aylul_calls_me: null, language: words.language, theme: 'system', updated_at: null }
  const app = open = await startApp('/projects/p1/threads/t1', {
    ...answers(),
    'GET /api/me': person,
    'GET /api/projects/p1/threads': [threadFixture, { ...threadFixture, id: 't2', title: 'Second conversation' }],
    'POST /api/threads/t2/session': fakeChoices,
    'GET /api/threads/t2/entries': [],
    'GET /api/threads/t2/operations': [],
    'GET /api/threads/t2/queue': [],
    ...table,
    'POST /api/threads/t1/turns': recorded(start),
    'POST /api/threads/t1/queue': recorded(start),
  }, person)
  const shown = async (id: string) => {
    await until(() => app.path().endsWith(id) && box() !== null && app.button('fake-large') !== undefined)
    await until(() => app.calls.includes(`GET /api/threads/${id}/operations`))
  }
  await shown('t1')
  const router = await loadTestRouter()
  return {
    app, sent,
    send: async () => {
      await until(() => app.button(words.send)?.disabled === false)
      await act(async () => app.button(words.send)!.click())
    },
    go: async (id: 't1' | 't2') => {
      await act(async () => { await router.navigate({ href: `/projects/p1/threads/${id}` }) })
      await shown(id)
    },
  }
}

describe('a message that could not be sent', () => {
  it.each([TEXT.en, TEXT.ar])('waits for its own conversation and is the same command when sent there again ($language)', async words => {
    let failing = true
    const { app, sent, send, go } = await conversations({ words, start: () => failing ? refused() : accepted() })
    typeInto(box(), words.first)
    await send()
    await until(() => app.text().includes('database is locked'))

    await go('t2')
    expect(box().value).toBe('')
    typeInto(box(), words.second)
    await go('t1')
    expect(box().value).toBe(words.first)
    expect(stored()).toContain(words.first)

    failing = false
    await send()
    await until(() => box().value === '')
    expect(stored()).not.toContain(words.first)
    expect(sent.map(message => message.prompt)).toEqual([words.first, words.first])
    expect(sent[1]!.command_id).toBe(sent[0]!.command_id)

    await go('t2')
    expect(box().value).toBe(words.second)
    await go('t1')
    expect(box().value).toBe('')
    expect(sent).toHaveLength(2)
  })

  it('goes once when Send is pressed twice at once', async () => {
    const { app, sent } = await conversations()
    typeInto(box(), TEXT.en.first)
    await until(() => app.button('Send')?.disabled === false)
    const button = app.button('Send')!
    await act(async () => { button.click(); button.click() })
    await until(() => box().value === '')
    await settle()
    expect(sent).toHaveLength(1)
  })

  it('does not come back once the person clears it', async () => {
    const { app, send, go } = await conversations({ start: refused })
    typeInto(box(), TEXT.en.first)
    await send()
    await until(() => app.text().includes('database is locked'))
    typeInto(box(), '')
    await go('t2')
    await go('t1')
    expect(box().value).toBe('')
  })

  it('is a new command once its words change, also after leaving', async () => {
    let failing = true
    const { app, sent, send, go } = await conversations({ start: () => failing ? refused() : accepted() })
    typeInto(box(), TEXT.en.first)
    await send()
    await until(() => app.text().includes('database is locked'))
    await go('t2')
    await go('t1')
    typeInto(box(), 'Lint it')
    failing = false
    await send()
    await until(() => box().value === '')
    expect(sent[1]!.prompt).toBe('Lint it')
    expect(sent[1]!.command_id).not.toBe(sent[0]!.command_id)
  })

  it.each([TEXT.en, TEXT.ar])('survives a reload as the same message, and leaves nothing once it is sent ($language)', async words => {
    const before = await conversations({ words, start: refused })
    typeInto(box(), words.first)
    await before.send()
    await until(() => before.app.text().includes('database is locked'))
    before.app.unmount()

    const after = await conversations({ words })
    expect(box().value).toBe(words.first)
    expect(after.sent).toEqual([])
    await after.send()
    await until(() => box().value === '')
    expect(after.sent.map(message => message.prompt)).toEqual([words.first])
    expect(after.sent[0]!.command_id).toBe(before.sent[0]!.command_id)
    expect(stored()).not.toContain(words.first)
    after.app.unmount()
    await conversations({ words })
    expect(box().value).toBe('')
  })

  it('stays cleared after a reload once the person clears it', async () => {
    const { app } = await conversations()
    typeInto(box(), TEXT.en.first)
    typeInto(box(), '')
    expect(stored()).not.toContain(TEXT.en.first)
    app.unmount()
    await conversations()
    expect(box().value).toBe('')
  })

  it('waits thirty days and no longer', async () => {
    const DAY = 24 * 60 * 60 * 1000
    const now = Date.now()
    const clock = vi.spyOn(Date, 'now')
    const { app } = await conversations()
    typeInto(box(), TEXT.en.first)
    app.unmount()
    clock.mockReturnValue(now + 29 * DAY)
    const later = await conversations()
    expect(box().value).toBe(TEXT.en.first)
    later.app.unmount()
    clock.mockReturnValue(now + 31 * DAY)
    await conversations()
    expect(box().value).toBe('')
    expect(stored()).not.toContain(TEXT.en.first)
  })

  it('says so when the browser cannot keep it, and still sends it', async () => {
    vi.stubGlobal('localStorage', Object.create({
      getItem: () => null, removeItem: () => {}, clear: () => {},
      setItem: () => { throw new DOMException('full', 'QuotaExceededError') },
    }))
    const { app, sent, send, go } = await conversations()
    typeInto(box(), TEXT.en.first)
    await until(() => app.text().includes('could not save these words'))
    await go('t2')
    expect(app.text()).not.toContain('could not save these words')
    await go('t1')
    expect(box().value).toBe(TEXT.en.first)
    await send()
    await until(() => box().value === '')
    expect(sent).toHaveLength(1)
    expect(app.text()).not.toContain('could not save these words')
  })
})

describe('the same conversation in two windows', () => {
  const KEY = 'shadows.unsent.thread:t1'
  /** What another window's box would have written, with the browser's word of it unless `untold`. */
  const elsewhere = (text: string | null, { untold = false } = {}) => {
    if (text === null) localStorage.removeItem(KEY)
    else localStorage.setItem(KEY, JSON.stringify({ text, at: Date.now() }))
    if (!untold) act(() => { window.dispatchEvent(new StorageEvent('storage', { key: KEY })) })
  }

  it('is one box: each shows what the other holds, and lets go of what the other sent', async () => {
    await conversations()
    typeInto(box(), TEXT.en.first)
    elsewhere(`${TEXT.en.first} and lint`)
    expect(box().value).toBe(`${TEXT.en.first} and lint`)
    elsewhere(null)
    expect(box().value).toBe('')
  })

  it('keeps both texts when it was not told of the other yet', async () => {
    const { app } = await conversations()
    typeInto(box(), TEXT.en.first)
    elsewhere(TEXT.en.second, { untold: true })
    typeInto(box(), `${TEXT.en.first} now`)
    await until(() => box().value === `${TEXT.en.second}\n\n${TEXT.en.first} now`)
    app.unmount()
    await conversations()
    expect(box().value).toBe(`${TEXT.en.second}\n\n${TEXT.en.first} now`)
  })
})

describe('pictures beside unsent words', () => {
  it('are said to be gone after a reload, until one is added again', async () => {
    const image = () => new File(['x'], 'shot.png', { type: 'image/png' })
    const paste = async () => {
      const event = new Event('paste', { bubbles: true, cancelable: true })
      Object.defineProperty(event, 'clipboardData', { value: { files: [image()] } })
      await act(async () => { box().dispatchEvent(event) })
    }
    const table = { 'POST /api/threads/t1/attachments': { id: 'a1', name: 'shot.png' } }
    const { app } = await conversations({ table })
    typeInto(box(), TEXT.en.first)
    await paste()
    await until(() => document.querySelector('[data-upload]') !== null)
    expect(app.text()).not.toContain('only words are kept')
    app.unmount()

    const after = await conversations({ table })
    expect(box().value).toBe(TEXT.en.first)
    expect(after.app.text()).toContain('The pictures you added are gone: only words are kept.')
    await paste()
    await until(() => document.querySelector('[data-upload]') !== null)
    expect(after.app.text()).not.toContain('only words are kept')
  })
})

describe('the words of a deleted conversation', () => {
  const gone = { ...threadFixture, removed_at: '2026-10-02T18:00:00Z' }

  it('go with it, while putting it away keeps them', async () => {
    const { app } = await conversations({ table: { 'DELETE /api/threads/t1': gone } })
    typeInto(box(), TEXT.en.first)
    await until(() => stored().includes(TEXT.en.first))
    await choose(app, 'Conversation options: Conversation 1', 'Archive')
    await settle()
    expect(stored()).toContain(TEXT.en.first)

    await until(() => app.button('Conversation options: Conversation 1') !== undefined)
    await choose(app, 'Conversation options: Conversation 1', 'Delete')
    await until(() => dialogButton('Delete') !== undefined)
    await act(async () => dialogButton('Delete')!.click())
    await until(() => app.path() === '/projects/p1/new')
    await until(() => !stored().includes(TEXT.en.first))
  })

  it('go when it was deleted from another place, and stay while that is not known', async () => {
    const before = await conversations()
    await before.go('t2')
    typeInto(box(), TEXT.en.second)
    before.app.unmount()

    const unread = await conversations({ table: { 'GET /api/threads/t2': refused } })
    await until(() => unread.app.calls.includes('GET /api/threads/t2'))
    await settle()
    expect(stored()).toContain(TEXT.en.second)
    unread.app.unmount()

    await conversations({ table: { 'GET /api/threads/t2': { ...gone, id: 't2' } } })
    await until(() => !stored().includes(TEXT.en.second))
  })
})

describe('a message on its way when the person leaves', () => {
  it.each([['turns', []], ['queue', [runningOperation()]]] as const)('is locked on return, and gone once taken (%s)', async (path, operations) => {
    let answer!: (response: Response) => void
    const { app, sent, go } = await conversations({
      start: () => new Promise<Response>(resolve => { answer = resolve }),
      table: { 'GET /api/threads/t1/operations': operations },
    })
    typeInto(box(), TEXT.en.first)
    await until(() => app.button(path === 'turns' ? 'Send' : 'Stop')?.disabled === false)
    await settle()
    act(() => { box().dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true })) })
    await until(() => sent.length === 1 && answer !== undefined)
    await go('t2')
    await go('t1')
    expect(box().value).toBe(TEXT.en.first)
    expect(box().readOnly).toBe(true)
    act(() => { box().dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true })) })
    await act(async () => answer(path === 'turns' ? accepted() : Response.json({ status: 'waiting', message: {
      id: 'q1', thread_id: 't1', position: 1, prompt: TEXT.en.first, model: 'fake-large', mode: 'acceptEdits', effort: 'high',
      focus: null, plan: null, last_error: null, created_at: 'x',
    } }, { status: 202 })))
    await until(() => box().value === '' && !box().readOnly)
    expect(sent).toHaveLength(1)
  })

  it('comes back when a reload cut the send, and is the same message sent again', async () => {
    const before = await conversations({ start: () => new Promise<Response>(() => {}) })
    typeInto(box(), TEXT.en.first)
    await before.send()
    await until(() => before.sent.length === 1)
    before.app.unmount()

    const after = await conversations()
    expect(box().value).toBe(TEXT.en.first)
    expect(box().readOnly).toBe(false)
    await after.send()
    await until(() => box().value === '')
    expect(after.sent[0]!.command_id).toBe(before.sent[0]!.command_id)
  })

  it('is gone on return when it was taken meanwhile', async () => {
    let answer!: (response: Response) => void
    const { sent, send, go } = await conversations({ start: () => new Promise<Response>(resolve => { answer = resolve }) })
    typeInto(box(), TEXT.en.first)
    await send()
    await until(() => answer !== undefined)
    await go('t2')
    await act(async () => answer(accepted()))
    await settle()
    expect(box().value).toBe('')
    await go('t1')
    expect(box().value).toBe('')
    expect(sent).toHaveLength(1)
  })
})
