import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { Behind } from './behind'

const daemon = vi.hoisted(() => ({
  turns: [] as Record<string, unknown>[], entries: [] as Record<string, unknown>[], permissions: [] as Record<string, unknown>[],
}))
vi.mock('@/api/sessions', () => ({ openSession: async () => ({ current: { mode: 'auto', model: 'opus', effort: null } }) }))
vi.mock('@/desktop', () => ({ noteCompanionSend: async () => {} }))
vi.mock('@/stream', () => ({ tabId: () => 'tab' }))
vi.mock('@/app/voice', () => ({ spoken: (text: string) => text }))
vi.mock('@/api/permissions', () => ({ listWaitingPermissions: async () => daemon.permissions }))
vi.mock('@/api/threads', () => ({
  listOperations: async () => daemon.turns,
  listEntries: async () => daemon.entries,
  // As Core does it: a message starts a turn, or waits while one runs.
  queueMessage: async () => {
    if (daemon.turns.some(turn => turn.finished_at === null)) return { status: 'waiting', message: { id: 'q' } }
    daemon.turns.unshift({ id: 'turn', status_kind: 'Running', finished_at: null })
    return { status: 'started', operation_id: 'turn' }
  },
  sendQueuedNow: async () => ({ status: 'steered', entry_id: 'e' }),
}))

const on = { working: vi.fn(), news: vi.fn() }
let behind: Behind
beforeEach(() => {
  vi.useFakeTimers()
  vi.clearAllMocks()
  daemon.turns = [{ id: 'old', status_kind: 'Completed', finished_at: 'then' }]
  daemon.entries = []
  daemon.permissions = []
  behind = new Behind('t', 'the Planner', on)
})
afterEach(() => { behind.close(); vi.useRealTimers() })

it('gives one result to a request and what was added to it, with the question that waits', async () => {
  await vi.advanceTimersByTimeAsync(10)
  const first = behind.ask('Plan a page')
  await vi.advanceTimersByTimeAsync(10)
  const added = behind.ask('With a search')
  await vi.advanceTimersByTimeAsync(10)
  expect(await first).toHaveProperty('note')

  daemon.entries = [
    { kind: 'AgentMessage', body: 'Planned.', card: null, operation_id: 'turn' },
    { kind: 'PersonQuestion', body: '', operation_id: 'turn', card: { question_id: 'q1', question: 'Which city?', options: [{ label: 'Mine' }], chosen: null } },
  ]
  daemon.turns[0] = { id: 'turn', status_kind: 'Completed', finished_at: 'now' }
  await vi.advanceTimersByTimeAsync(2_000)
  expect(await added).toEqual({ reply: 'Planned.', questions: [{ question_id: 'q1', question: 'Which city?', choices: ['Mine'] }] })
  expect(on.news).not.toHaveBeenCalled()
})

it('tells once of a permission that waits, and of a turn the person started on the screen', async () => {
  await vi.advanceTimersByTimeAsync(10)
  daemon.turns.unshift({ id: 'typed', status_kind: 'Running', finished_at: null })
  daemon.permissions = [{ thread_id: 't', request_id: 'p', title: 'git push' }, { thread_id: 'other', request_id: 'o', title: 'x' }]
  await vi.advanceTimersByTimeAsync(4_000)
  expect(on.news).toHaveBeenCalledTimes(1)
  expect(on.news.mock.calls[0][0]).toContain('git push')
  daemon.turns[0] = { id: 'typed', status_kind: 'Failed', failure_reason: 'No network', finished_at: 'now' }
  await vi.advanceTimersByTimeAsync(2_000)
  expect(on.news).toHaveBeenCalledTimes(2)
  expect(on.news.mock.calls[1][0]).toContain('No network')
})
