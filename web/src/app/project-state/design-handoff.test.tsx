// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { answers } from '@/test/fake-daemon'
import { threadKeys } from '@/api/threads'
import { agentEntry, threadFixture } from '@/test/contract-fixtures'
import { startApp, until, type Answer, type TestApp, typeInto } from '@/test/test-app'

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined })
const path = '/api/projects/p1/mockups/m1/revisions/2'
const ask = { command_id: 'handoff:original', prompt: 'Review m1 v2', model: 'fake-large', mode: 'acceptEdits', effort: 'high' }
const saved = {
  project_id: 'p1', mockup_id: 'm1', revision: 2, screen_id: 'E15', screen_revision: 1,
  design_thread_id: 'd1', approved_at: '2026-12-12', entry_file: 'index.html',
  regions: [], files: [{ path: 'index.html', media_type: 'text/html' }],
}
async function open(overrides: Record<string, Answer> = {}) {
  const table = answers()
  table['GET /api/projects/p1/mockups'] = { items: [{ ...saved, revision: 3, approved_at: null }, saved] }
  table['GET ' + path] = saved
  table['GET ' + path + '/preview'] = () => new Response('<main>Design</main>')
  table['POST ' + path + '/handoff'] = async (r: Request) => {
    const { action } = await r.json()
    return Response.json({ action, entry_id: 'hand', thread_id: 't1', mockup_id: 'm1', revision: 2, ask: action === 'ask' ? ask : null })
  }
  let n = 0
  table['POST /api/threads/t1/queue'] = () => {
    if (++n === 1) throw new TypeError('Lost response')
    return Response.json({ status: 'waiting', message: { id: 'q' } })
  }
  const a = app = await startApp('/projects/p1/state?view=mockups&mockup_id=m1&revision=2', { ...table, ...overrides })
  await until(() => a.text().includes('Approved revision 2'))
  expect(a.button('Send to Planner')).toBeDefined()
  await act(async () => a.button('Send to Planner')!.click())
  await until(() => a.button('Send reference')?.disabled === false)
  return a
}
it('handoff_stays_on_approved_v2_after_v3 and reference_only_posts_no_message', async () => {
  const a = await open()
  expect(a.calls).not.toContain('POST ' + path + '/handoff')
  await act(async () => a.button('Send reference')!.click())
  await until(() => a.text().includes('Reference delivered'))
  expect(a.calls).toContain('POST ' + path + '/handoff')
  expect(a.calls).not.toContain('POST /api/threads/t1/queue')
})
async function reviewQuestion(a: TestApp, question = 'Review') {
  await act(async () => a.checkbox('Send and ask Planner')!.click())
  await until(() => a.container.querySelector('[aria-label="Planner question"]') !== null)
  typeInto(a.container.querySelector<HTMLTextAreaElement>('[aria-label="Planner question"]')!, question)
  await until(() => a.button('Review question')?.disabled === false)
  await act(async () => a.button('Review question')!.click())
  await until(() => a.button('Confirm and ask')?.disabled === false)
}
it('retry_only_the_failed_question', async () => {
  const a = await open()
  await reviewQuestion(a)
  await act(async () => a.button('Confirm and ask')!.click())
  await until(() => a.button('Retry message') !== undefined)
  await act(async () => a.button('Retry message')!.click())
  await until(() => a.text().includes('Question queued'))
  expect(a.calls.filter(x => x.endsWith('/handoff'))).toHaveLength(1)
  const messages = a.bodies.filter(x => (x as typeof ask).command_id === ask.command_id)
  expect(messages).toHaveLength(2)
  expect(messages[0]).toEqual(messages[1])
})
it.each([
  [{ status: 'started', operation_id: 'op' }, 'Question started'],
  [{ status: 'waiting', message: { id: 'q' } }, 'Question queued'],
])('confirmed_question_starts_or_waits: %s', async (result, status) => {
  const a = await open({ 'POST /api/threads/t1/queue': result })
  await reviewQuestion(a, 'Check the navigation')
  expect(a.calls).not.toContain('POST ' + path + '/handoff')
  expect(a.text()).toContain('Check the navigation')
  await act(async () => a.button('Confirm and ask')!.click())
  await until(() => a.text().includes(status))
  expect(a.bodies).toContainEqual(expect.objectContaining({
    question: { text: 'Check the navigation', model: 'fake-large', mode: 'acceptEdits', effort: 'high' },
  }))
  expect(a.calls.filter(call => call.endsWith('/handoff') || call === 'POST /api/threads/t1/queue'))
    .toEqual(['POST ' + path + '/handoff', 'POST /api/threads/t1/queue'])
})
it('replays a lost handoff before attempting to queue the question', async () => {
  let calls = 0
  const a = await open({
    ['POST ' + path + '/handoff']: () => {
      if (++calls === 1) throw new TypeError('Lost handoff response')
      return Response.json({ action: 'ask', entry_id: 'hand', thread_id: 't1', mockup_id: 'm1', revision: 2, ask })
    },
    'POST /api/threads/t1/queue': { status: 'started', operation_id: 'op' },
  })
  await reviewQuestion(a)
  await act(async () => a.button('Confirm and ask')!.click())
  await until(() => a.button('Retry handoff')?.disabled === false)
  expect(a.calls).not.toContain('POST /api/threads/t1/queue')
  await act(async () => a.button('Retry handoff')!.click())
  await until(() => a.text().includes('Question started'))
  const handoffs = a.bodies.filter(x => (x as { action?: string }).action === 'ask')
  expect(handoffs).toHaveLength(2)
  expect(handoffs[0]).toEqual(handoffs[1])
})
it('reload_never_autosends and copied cards cannot retry', async () => {
  const entry = { ...agentEntry('hand', 'Approved design'), kind: 'DesignHandoff',
    card: { ...saved, thread_id: 't1', action: 'ask', ask, screen: { id: 'E15', revision: 1 } } }
  const copy = { ...entry, id: 'copy', ordinal: entry.ordinal + 1, card: { ...entry.card, thread_id: 'other' } }
  const a = app = await startApp('/projects/p1/threads/t1', { ...answers(), 'GET /api/threads/t1/entries': [entry, copy] })
  await until(() => !!a.button('Retry message'))
  expect(a.buttons('Retry message')).toHaveLength(1)
  expect(a.calls).not.toContain('POST /api/threads/t1/queue')
})

it('pins the visible recipient through list reordering and never substitutes a removed Planner', async () => {
  const another = { ...threadFixture, id: 't2', title: 'Another Planner' }
  let threads = [threadFixture]
  const a = await open({ 'GET /api/projects/p1/threads': () => Response.json(threads) })
  const refresh = () => act(async () => { await a.queryClient.invalidateQueries({ queryKey: threadKeys.list('p1') }) })
  const recipient = () => a.container.querySelector<HTMLSelectElement>('section[aria-label="Planner handoff"] select')!
  expect(recipient().value).toBe('t1')
  typeInto(a.container.querySelector<HTMLTextAreaElement>('[aria-label="Note"]')!, 'For the original Planner')
  threads = [another, threadFixture]
  await refresh()
  await until(() => Array.from(recipient().options).some(o => o.value === 't2'))
  expect(recipient().value).toBe('t1')
  threads = [another]
  await refresh()
  await until(() => a.button('Send reference')?.disabled === true)
  expect(a.calls).not.toContain('POST ' + path + '/handoff')
})
