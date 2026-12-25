// @vitest-environment happy-dom
//
// Declining a proposal, with or without a reason, wherever it can be declined.

import { act } from 'react'
import { afterEach, describe, expect, it } from 'vitest'
import type { DecisionRecord, VisionProposal } from '@/api/design'
import type { ThreadEntry } from '@/api/threads'
import { entryOfKind, runningOperation, visionProposalEntry, waitingDecision, waitingVision } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type Answer, type TestApp, startApp, typeInto, until } from '@/test/test-app'

let open: TestApp | null = null
afterEach(() => {
  open?.unmount()
  open = null
  localStorage.clear()
})

const CONVERSATION = '/projects/p1/threads/t1'
const WAITING = '/projects/p1/waiting'
const DECLINE = 'POST /api/projects/p1/vision-proposals/p1/decline'
const QUEUE = 'POST /api/threads/t1/queue'
const WHY = 'Decline and say why…'
const BOTH = 'Decline and send as my next message'

const vision: VisionProposal = { id: 'p1', thread_id: 't1', connection_id: null, grant_id: null, action: 'add', field: 'goals',
  item_id: null, text: 'Ship', old_text: null, expected_item_revision: null, status: 'Pending',
  outdated: false, created_at: '2026-10-12T00:00:00Z', entry_ordinal: null, withdrawn_at: null }

const reason = () => [...document.querySelectorAll('label')].find(label => label.textContent === 'Why you decline it')
  ?.parentElement?.querySelector('textarea') ?? null
const composer = () => document.querySelector<HTMLTextAreaElement>('[data-composer-input] textarea')
const count = (app: TestApp, call: string) => app.calls.filter(made => made === call).length
const started = () => Response.json({ status: 'started', operation_id: 'op1' }, { status: 202 })
const lost = () => Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'the disk is full' }, { status: 503 })

/** A vision proposal in its conversation, declined for good once Core has answered so. */
async function start(routes: Record<string, Answer> = {}) {
  let live = vision
  open = await startApp(CONVERSATION, {
    ...answers({ entries: [visionProposalEntry('e1', vision)] }),
    'GET /api/projects/p1/vision-proposals': () => Response.json([live]),
    [DECLINE]: () => {
      live = { ...live, status: 'Declined' }
      return Response.json({ kind: 'vision', id: 'p1' })
    },
    [QUEUE]: started,
    'GET /api/threads/t1/queue': [],
    ...routes,
  })
  await until(() => open?.button(WHY) !== undefined || reason() !== null)
  return open
}

async function write(app: TestApp, words: string) {
  await act(async () => app.button(WHY)?.click())
  await until(() => reason() !== null)
  typeInto(reason()!, words)
}

const sent = (app: TestApp) => app.bodies.filter((body): body is { prompt: string; command_id: string } =>
  typeof body === 'object' && body !== null && 'prompt' in body)

describe('declining a proposal in its conversation', () => {
  it('says why in one press: the refusal, then the words as the person’s next message, with the proposal named', async () => {
    const app = await start()
    await act(async () => app.button(WHY)?.click())
    await until(() => document.activeElement === reason())
    typeInto(reason()!, 'Too early for a release')

    const press = app.button(BOTH)
    await act(async () => { press?.click(); press?.click() })
    await until(() => count(app, QUEUE) === 1)

    expect(app.calls.indexOf(DECLINE)).toBeLessThan(app.calls.indexOf(QUEUE))
    expect(sent(app)[0]?.prompt).toContain('Ship')
    expect(sent(app)[0]?.prompt).toContain('Too early for a release')
    expect(sent(app)[0]).toMatchObject({ model: 'fake-large' })
    await until(() => app.text().includes('Declined') && reason() === null)
    expect(count(app, DECLINE)).toBe(1)
    expect(count(app, QUEUE)).toBe(1)
    // The control it was on is gone: the next words go in the message box.
    await until(() => document.activeElement === composer())
  })

  it('needs no reason, and then sends nothing', async () => {
    const app = await start()
    await act(async () => app.button('Decline')?.click())
    await until(() => app.text().includes('Declined'))
    expect(app.calls).not.toContain(QUEUE)
  })

  it('sends nothing when Core did not decline, and keeps the words', async () => {
    const app = await start({ [DECLINE]: lost })
    await write(app, 'Too early')
    await act(async () => app.button(BOTH)?.click())
    await until(() => app.text().includes('the disk is full'))
    expect(app.calls).not.toContain(QUEUE)
    expect(reason()?.value).toBe('Too early')
  })

  it('keeps words that did not arrive on the card, says so, and sends the same message again', async () => {
    let up = false
    const app = await start({ [QUEUE]: () => up ? started() : lost() })
    await write(app, 'Too early')
    await act(async () => app.button(BOTH)?.click())
    await until(() => app.button('Send as my next message') !== undefined && app.text().includes('the disk is full'))
    expect(reason()?.value).toBe('Too early')

    up = true
    await act(async () => app.button('Send as my next message')?.click())
    await until(() => reason() === null)
    const [first, second] = sent(app)
    expect(second).toEqual(first)
    expect(count(app, DECLINE)).toBe(1)
  })

  it('still holds the words after the page was left', async () => {
    const app = await start({ [DECLINE]: lost })
    await write(app, 'Too early')
    app.unmount()
    await start()
    await until(() => reason()?.value === 'Too early')
  })

  it('waits its turn while the agent works', async () => {
    const waiting = { id: 'q1', prompt: 'words', created_at: 'now', position: 1, last_error: null, attachments: [], notice: null }
    const app = await start({
      'GET /api/threads/t1/operations': [runningOperation()],
      [QUEUE]: () => Response.json({ status: 'waiting', message: waiting }, { status: 202 }),
    })
    await write(app, 'Too early')
    await act(async () => app.button(BOTH)?.click())
    await until(() => count(app, QUEUE) === 1 && reason() === null)
    expect(app.calls).not.toContain('POST /api/threads/t1/turns')
  })
})

it('a_proposed_decision_is_declined_with_its_reason', async () => {
  let live = { id: 'D1', version: 1, project_id: 'p1', title: 'Use SQLite', decision: 'Store everything in SQLite.',
    connection_id: null, grant_id: null, thread_id: 't1', entry_ordinal: null, withdrawn_at: null,
    rationale: 'One file, no server.', source: 'planner', state: 'proposed', approved_by: null,
    created_at: '2026-11-16T00:00:00Z' } as DecisionRecord
  const entry: ThreadEntry = { ...entryOfKind('e1', 'AgentMessage', 'Proposed decision D1'), kind: 'DecisionProposal',
    card: { ...live } as unknown as ThreadEntry['card'] }
  const app = open = await startApp(CONVERSATION, {
    ...answers({ entries: [entry] }),
    'GET /api/projects/p1/decisions': () => Response.json([live]),
    'POST /api/projects/p1/decisions/D1/decline': () => {
      live = { ...live, state: 'declined' }
      return Response.json({ kind: 'decision', id: 'D1', version: 1 })
    },
    [QUEUE]: started,
  })
  await until(() => app.button(WHY) !== undefined)
  await write(app, 'We need two writers')
  await act(async () => app.button(BOTH)?.click())
  await until(() => sent(app).length === 1 && app.text().includes('Declined'))
  expect(sent(app)[0]?.prompt).toContain('D1')
  expect(sent(app)[0]?.prompt).toContain('Use SQLite')
  expect(sent(app)[0]?.prompt).toContain('We need two writers')
})

describe('declining on the waiting page', () => {
  const page = async (item: VisionProposal & { kind: 'vision' }, routes: Record<string, Answer> = {}) => {
    let declined = false
    const path = `POST /api/projects/p1/vision-proposals/${item.id}/decline`
    open = await startApp(WAITING, {
      ...answers(),
      'GET /api/projects/p1/waiting': () => Response.json({ items: declined ? [waitingDecision] : [item, waitingDecision], answered: [] }),
      [path]: () => {
        declined = true
        return Response.json({ kind: 'vision', id: item.id })
      },
      [QUEUE]: started,
      ...routes,
    })
    await until(() => open?.button('Decline') !== undefined)
    return open
  }

  it('sends the reason to the conversation that proposed it, then shows the next proposal', async () => {
    const app = await page({ ...waitingVision, thread_id: 't1' })
    await write(app, 'Too early')
    await act(async () => app.button(BOTH)?.click())
    await until(() => app.text().includes('Choose SQLx') && app.text().includes('1 of 1'))
    expect(sent(app)[0]?.prompt).toContain('Too early')
    expect(reason()).toBeNull()
  })

  it('stays on the proposal until its words have arrived', async () => {
    let up = false
    const app = await page({ ...waitingVision, thread_id: 't1' }, { [QUEUE]: () => up ? started() : lost() })
    await write(app, 'Too early')
    await act(async () => app.button(BOTH)?.click())
    await until(() => app.text().includes('the disk is full'))
    expect(reason()?.value).toBe('Too early')
    expect(app.text()).not.toContain('Choose SQLx')

    up = true
    await act(async () => app.button('Send as my next message')?.click())
    await until(() => app.text().includes('Choose SQLx'))
  })

  it('offers no reason where no conversation would hear it', async () => {
    const app = await page({ ...waitingVision, thread_id: null })
    expect(app.button(WHY)).toBeUndefined()
    expect(app.text()).toContain('an agent outside Shadows')
  })
})
