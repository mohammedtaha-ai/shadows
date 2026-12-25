// @vitest-environment happy-dom
//
// Why a turn stopped, as the conversation says it: the cause Core names, what the person can do
// next, and the original text as it came. Sending the message again goes through the message box's
// own send, once a press, and leaves what the box holds alone.

import { act } from 'react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { Person } from '@/api/person'
import type { Operation, ThreadEntry } from '@/api/threads'
import { agentEntry, completedOperation, threadFixture, userEntry } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type Answer, type TestApp, startApp, typeInto, until } from '@/test/test-app'

let open: TestApp | null = null
afterEach(() => {
  open?.unmount()
  open = null
  vi.restoreAllMocks()
  localStorage.clear()
  sessionStorage.clear()
})

const SIGNED_OUT = 'Authentication required: API Error: 401 Please run /login'
const TEN = Date.UTC(2026, 11, 25, 22, 0) / 1000
const moment = (seconds: number, locale?: string) =>
  new Date(seconds * 1000).toLocaleString(locale, { dateStyle: 'medium', timeStyle: 'short' })

const stopped = (extra: Partial<Operation>): Operation => ({
  ...completedOperation(null), status_kind: 'Failed', stop_cause: 'other', ...extra,
})
const signedOut = stopped({ stop_cause: 'sign_in', failure_reason: SIGNED_OUT })
const limited = (reported: boolean, resets_at: number | null = TEN) => stopped({
  stop_cause: 'limit', failure_reason: "You've hit your limit", limit: { account: null, reported, resets_at },
})

interface Sent { command_id: string; prompt: string; attachments?: string[]; focus: unknown }

async function conversation(operations: Operation[], { entries = [userEntry('u1', 'Fix the tests')], language = 'en', table = {}, start }: {
  entries?: ThreadEntry[]
  language?: 'en' | 'ar'
  table?: Record<string, Answer>
  start?: () => Response | Promise<Response>
} = {}) {
  const sent: Sent[] = []
  const person: Person = { name: null, aylul_calls_me: null, language, theme: 'system', updated_at: null }
  const app = open = await startApp('/projects/p1/threads/t1', {
    ...answers({ entries, operations }), 'GET /api/me': person, ...table,
    'POST /api/threads/t1/turns': async (request: Request) => {
      sent.push(await request.clone().json() as Sent)
      return start?.() ?? Response.json({ operation_id: 'op2' }, { status: 202 })
    },
  }, person)
  await until(() => app.sources.some(source => source.param('thread_id') === 't1'))
  await act(async () => app.sources.find(source => source.param('thread_id') === 't1')!.caughtUp(0))
  return { app, sent }
}

const notes = () => [...document.querySelectorAll<HTMLElement>('main [data-turn-stop]')]
const note = async () => {
  await until(() => notes().length > 0)
  return notes().at(-1)!
}
const original = (from: HTMLElement) => from.querySelector('details')
const settle = () => act(async () => { await new Promise(resolve => setTimeout(resolve, 30)) })

describe('why a turn stopped', () => {
  it('signed out: says so and how to sign in, with the original text folded beside it', async () => {
    const { app } = await conversation([signedOut])
    const said = await note()
    await until(() => said.textContent!.includes('Claude Code is signed out'))
    expect(said.textContent).toContain('In a terminal, run this command, then send the message again:')
    expect(said.querySelector('code')?.textContent).toBe('claude auth login')
    expect(original(said)?.open).toBe(false)
    expect(original(said)?.textContent).toContain(SIGNED_OUT)
    // The header says it too, not only that something failed.
    expect(app.container.textContent).toContain('Signed out')
  })

  it('says it in Arabic, with the original text left to right', async () => {
    await conversation([signedOut], { language: 'ar' })
    const said = await note()
    await until(() => said.textContent!.includes('Claude Code يحتاج تسجيل الدخول'))
    expect(said.querySelector('code')?.getAttribute('dir')).toBe('ltr')
    expect(original(said)?.querySelector('summary')?.textContent).toBe('النص الأصلي')
    expect(original(said)?.querySelector('p')?.getAttribute('dir')).toBe('ltr')
    expect([...said.querySelectorAll('button')].map(button => button.textContent)).toEqual(['أعد الإرسال'])
  })

  it('Codex is signed in to the folder Shadows gives it', async () => {
    await conversation([signedOut], { table: { 'GET /api/projects/p1/threads': [{ ...threadFixture, harness: 'codex' }] } })
    const said = await note()
    expect(said.querySelector('code')?.textContent).toBe('codex login')
    expect(said.textContent).toContain('CODEX_HOME')
  })

  it('a usage limit: names the time only when the provider gave it', async () => {
    await conversation([limited(true)])
    expect((await note()).textContent).toContain(`Limit ends: ${moment(TEN)}`)
    open!.unmount()

    for (const unknown of [limited(false), limited(true, null)]) {
      const { app } = await conversation([unknown])
      const said = await note()
      expect(said.textContent).toContain('Usage limit reached')
      expect(said.textContent).toContain('Limit ends: time not known')
      expect(said.textContent).not.toContain(moment(TEN))
      expect(app.container.textContent).toContain('Usage limit')
      app.unmount()
    }
  })

  it('a restart that cut the turn is not called a failure', async () => {
    const { app } = await conversation([stopped({
      status_kind: 'Interrupted', stop_cause: 'restart', interrupt_reason: 'PreviousRuntimeEnded { exit: None }',
    })])
    const said = await note()
    expect(said.textContent).toContain('A restart cut this reply')
    // Core's own code for it is no original text of anybody's.
    expect(original(said)).toBeNull()
    expect(app.container.textContent).toContain('Cut by a restart')
    expect(app.container.textContent).not.toContain('Failed')
  })

  it('a reply that a sudden stop cut says so where its words end, also once others followed', async () => {
    const cut = { ...agentEntry('a1', 'Half of an ans'), card: { cut_at: '2026-12-25T10:00:00Z' } }
    const { app } = await conversation([completedOperation(null)], { entries: [userEntry('u1', 'Fix the tests'), cut, agentEntry('a2', 'All of it.')] })
    const said = () => [...app.container.querySelectorAll('[data-entry-kind=AgentMessage]')].map(row => row.textContent!.includes('was cut here'))
    await until(() => said().length === 2)
    expect(said()).toEqual([true, false])
  })

  it('any other failure shows its own text', async () => {
    await conversation([stopped({ failure_reason: 'API Error: 500 Internal server error' })])
    const said = await note()
    expect(said.textContent).toContain('The reply stopped with an error')
    expect(original(said)?.textContent).toContain('API Error: 500 Internal server error')
  })

  it('says nothing of a turn the person stopped or one that finished', async () => {
    const { app } = await conversation([stopped({ status_kind: 'Cancelled', stop_cause: null })])
    await until(() => app.container.textContent!.includes('Stopped'))
    expect(notes()).toHaveLength(0)
  })

  it('learns the cause when the turn fails while the person watches', async () => {
    let operations: Operation[] = [{ ...completedOperation(null), status_kind: 'Running' }]
    const { app } = await conversation([], { table: { 'GET /api/threads/t1/operations': () => Response.json(operations) } })
    await until(() => app.container.textContent!.includes('Running'))
    expect(notes()).toHaveLength(0)
    operations = [{ ...signedOut, seq: 9 }]
    await act(async () => {
      app.sources.find(source => source.param('thread_id') === 't1')!
        .durable(9, 'OperationFailed', 'op1', { status_kind: 'Failed', cancel_requested: false })
    })
    expect((await note()).textContent).toContain('Claude Code is signed out')
  })
})

describe('sending it again', () => {
  const press = async (times = 1) => {
    const button = [...(await note()).querySelectorAll('button')].find(found => found.textContent === 'Send again')!
    await act(async () => { for (let i = 0; i < times; i += 1) button.click() })
  }
  const box = () => document.querySelector<HTMLTextAreaElement>('main textarea')!

  it('sends the same words and pictures once, however often it is pressed, beside what the box holds', async () => {
    const picture = { id: 'a1', media_type: 'image/png', name: null }
    const { app, sent } = await conversation([signedOut], {
      entries: [{ ...userEntry('u1', 'Fix the tests'), attachments: [picture] }],
    })
    await until(() => app.button('fake-large') !== undefined)
    await act(async () => typeInto(box(), 'Another thought'))
    await press(3)
    await until(() => sent.length > 0)
    await settle()
    expect(sent).toHaveLength(1)
    expect(sent[0]).toMatchObject({ prompt: 'Fix the tests', attachments: ['a1'], focus: null })
    expect(box().value).toBe('Another thought')
    // The new turn runs: there is nothing left to send again.
    await until(() => app.button('Send again') === undefined)
  })

  it('is the same message when its first try did not arrive for certain', async () => {
    const { app, sent } = await conversation([signedOut], {
      start: () => Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'database is locked' }, { status: 500 }),
    })
    await until(() => app.button('fake-large') !== undefined)
    await press()
    await until(() => sent.length === 1 && app.button('Send again')?.disabled === false)
    // The failure is told, and the box is not filled behind the person's back.
    expect(app.container.querySelector('[role="alert"]')).not.toBeNull()
    expect(box().value).toBe('')
    await press()
    await until(() => sent.length === 2)
    expect(sent[1]!.command_id).toBe(sent[0]!.command_id)
  })

  it('says so when the session cannot take a message yet', async () => {
    const { app, sent } = await conversation([signedOut], { table: { 'POST /api/threads/t1/session': () => new Promise<Response>(() => {}) } })
    await press()
    await until(() => notes().at(-1)!.textContent!.includes('The session is not ready yet.'))
    expect(sent).toHaveLength(0)
    expect(app.button('Send again')?.disabled).toBe(false)
  })

  it('is offered for the newest turn only; an older one keeps its reason', async () => {
    const later = { ...userEntry('u2', 'And now?'), operation_id: 'op2' }
    const { app } = await conversation([{ ...completedOperation(null), id: 'op2', seq: 5 }, signedOut], {
      entries: [userEntry('u1', 'Fix the tests'), later, { ...agentEntry('a2', 'Done.'), operation_id: 'op2' }],
    })
    const said = await note()
    await until(() => said.textContent!.includes('is signed out'))
    expect(app.button('Send again')).toBeUndefined()
    // It stands with its own turn, before the next message.
    expect(said.compareDocumentPosition([...document.querySelectorAll('main p')].find(p => p.textContent === 'And now?')!)
      & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
  })

  it('is not offered where the message cannot go again whole, or was not the person\'s', async () => {
    const aboutTask = { ...userEntry('u1', 'Change this task'), refs: [{ Workflow: 'w1' }, { Task: 'task-1' }] }
    await conversation([signedOut], { entries: [aboutTask] })
    expect((await note()).querySelector('button')).toBeNull()
    open!.unmount()

    const notice = { ...userEntry('u1', 'T1 finished'), author: { kind: 'Executor', id: 'x' } } as ThreadEntry
    await conversation([signedOut], { entries: [notice] })
    expect((await note()).querySelector('button')).toBeNull()
  })
})
