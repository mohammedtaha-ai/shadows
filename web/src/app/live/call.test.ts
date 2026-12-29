import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { currentCall, endCall, startCall } from './call'
import type { BehindEvents } from './behind'
import type { LineEvents } from './line'

const parts = vi.hoisted(() => ({
  line: null as unknown as LineEvents, sent: [] as string[][], opened: [] as unknown[], refuse: null as string | null, answer: (() => {}) as (result: object) => void, kept: [] as string[], behind: null as unknown as BehindEvents, lose: () => {}, speak: () => {}, hungUp: 0, closed: 0,
}))
vi.mock('@/api/speech', () => ({
  keepSpoken: async (_thread: string, _id: string, by: string, text: string) => { parts.kept.push(`${by}: ${text}`) },
  openLiveCall: async (_thread: string, cut?: unknown) => {
    if (cut !== undefined) parts.opened.push(cut)
    if (parts.refuse !== null) throw new Error(parts.refuse)
    return { agent: 'the Planner', id: 'c', socket: 'wss://voice', key: `key${parts.sent.length + 1}` }
  },
}))
vi.mock('@/api/threads', () => ({ getThread: async () => ({ project_id: 'p', profile: null }) }))
vi.mock('@/app/voice', () => ({ stopSpeaking: () => {}, endListening: () => {} }))
vi.mock('./sound', () => ({ Sound: { open: async (piece: (pcm: string) => void, _tick: unknown, lost: () => void) => {
  parts.lose = lost
  parts.speak = () => piece('pcm')
  return { close: () => { parts.closed += 1 }, hush() {}, level: () => 0, speaking: false }
} } }))
vi.mock('./line', () => ({ Line: class {
  private readonly sent: string[] = []
  constructor(_call: unknown, events: LineEvents) { parts.line = events; parts.sent.push(this.sent) }
  hear() { this.sent.push('sound') }
  answer(id: string, _tool: string, result: object) { this.sent.push(`answer ${id} ${JSON.stringify(result)}`) }
  tell(news: string) { this.sent.push(news) }
  hangUp() { parts.hungUp += 1 }
} }))
vi.mock('./behind', () => ({ Behind: class {
  constructor(_thread: string, _agent: string, events: BehindEvents) { parts.behind = events }
  close() {}
  ask() { return new Promise(resolve => { parts.answer = resolve }) }
} }))

const MINUTE = 60_000
beforeEach(async () => {
  vi.useFakeTimers()
  parts.hungUp = parts.closed = 0
  parts.sent = []
  parts.opened = []
  parts.refuse = null
  await startCall('t')
  parts.line.ready()
})
afterEach(() => { endCall(); vi.useRealTimers() })

it('does not count the silence while the agent works, and counts it afresh after', async () => {
  parts.behind.working(true)
  parts.line.words('1', 'voice', 'I will look.')
  await vi.advanceTimersByTimeAsync(30 * MINUTE)
  expect(currentCall()?.phase).toBe('talking')
  parts.behind.working(false)
  await vi.advanceTimersByTimeAsync(9 * MINUTE)
  expect(currentCall()?.phase).toBe('talking')
  await vi.advanceTimersByTimeAsync(2 * MINUTE)
  expect(currentCall()?.phase).toBe('ended')
  expect(parts.hungUp).toBe(1)
})

it('ends the call and hangs up when no microphone is left', () => {
  parts.lose()
  expect(currentCall()).toMatchObject({ phase: 'ended', problem: 'The microphone was disconnected.' })
  expect(parts.hungUp).toBe(1)
  expect(parts.closed).toBe(1)
})

it('keeps the words of a call that ends before they were complete', async () => {
  parts.kept = []
  parts.line.words('1', 'person', 'Good night')
  endCall()
  await vi.advanceTimersByTimeAsync(0)
  expect(parts.kept).toEqual(['person: Good night'])
})

it('goes on over the next key when a limit cuts the call, and the agent’s answer reaches it', async () => {
  parts.kept = []
  parts.line.words('1', 'person', 'Plan a page')
  parts.line.asks('ask-1', 'ask_agent', { request: 'Plan a page' })
  await vi.advanceTimersByTimeAsync(1_000)
  parts.line.limit({ code: 'quota_exceeded' })
  expect(currentCall()).toMatchObject({ phase: 'talking', reconnecting: true })
  await vi.advanceTimersByTimeAsync(0)
  expect(parts.kept).toEqual(['person: Plan a page'])
  expect(parts.opened).toEqual([{ key: 'key1', tried: [], error: { code: 'quota_exceeded' } }])
  parts.line.ready()
  expect(currentCall()).toMatchObject({ phase: 'talking', reconnecting: false })
  parts.speak()
  parts.answer({ reply: 'Planned.' })
  await vi.advanceTimersByTimeAsync(0)
  const [before, after] = parts.sent
  expect(before).toEqual([])
  expect(after).toEqual(['sound', expect.stringContaining('Planned.')])
  expect(parts.closed).toBe(0)

  // Cut again before the voice has told it to the end: the third call is given it once more.
  parts.line.words('1', 'voice', 'I have pl')
  parts.line.limit({})
  await vi.advanceTimersByTimeAsync(0)
  expect(parts.opened[1]).toMatchObject({ key: 'key2', tried: ['key1'] })
  expect(parts.sent[2]).toEqual([expect.stringContaining('Planned.')])
  // Told to the end, it is not repeated; and a call that held is a new interruption when cut.
  parts.line.ready()
  parts.line.words('1', 'voice', 'I have planned it.')
  parts.line.said('1')
  await vi.advanceTimersByTimeAsync(11_000)
  parts.line.limit({})
  await vi.advanceTimersByTimeAsync(0)
  expect(parts.opened[2]).toMatchObject({ key: 'key3', tried: [] })
  expect(parts.sent[3]).toEqual([])
})

it('ends the call with the reason when no key is left', async () => {
  parts.refuse = 'The key “Free” is at its limit until 2026-07-02T07:00:00.000000000Z.\nGemini refused the key “Old”.'
  parts.line.limit({})
  await vi.advanceTimersByTimeAsync(0)
  const { phase, reconnecting, problem } = currentCall()!
  expect([phase, reconnecting, parts.closed, parts.opened.length]).toEqual(['ended', false, 1, 1])
  expect(problem).toMatch(/“Free” is at its limit until .*\d:\d\d.*\. Gemini refused the key “Old”\.$/)
  expect(problem).not.toContain('2026-07')
})

it('opens nothing for a call the person ended while it was cut off', async () => {
  parts.line.limit({})
  endCall()
  await vi.advanceTimersByTimeAsync(3_000)
  expect(parts.opened).toEqual([])
  expect(currentCall()).toBeNull()
})
