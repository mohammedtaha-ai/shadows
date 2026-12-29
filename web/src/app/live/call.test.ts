import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { currentCall, endCall, startCall } from './call'
import type { BehindEvents } from './behind'
import type { LineEvents } from './line'

const parts = vi.hoisted(() => ({
  line: null as unknown as LineEvents, kept: [] as string[], behind: null as unknown as BehindEvents, lose: () => {}, hungUp: 0, closed: 0,
}))
vi.mock('@/api/speech', () => ({
  keepSpoken: async (_thread: string, _id: string, by: string, text: string) => { parts.kept.push(`${by}: ${text}`) },
  openLiveCall: async () => ({ agent: 'the Planner', id: 'c', socket: 'wss://voice' }),
}))
vi.mock('@/api/threads', () => ({ getThread: async () => ({ project_id: 'p', profile: null }) }))
vi.mock('@/app/voice', () => ({ stopSpeaking: () => {}, endListening: () => {} }))
vi.mock('./sound', () => ({ Sound: { open: async (_piece: unknown, _tick: unknown, lost: () => void) => {
  parts.lose = lost
  return { close: () => { parts.closed += 1 }, hush() {}, level: () => 0, speaking: false }
} } }))
vi.mock('./line', () => ({ Line: class {
  constructor(_call: unknown, events: LineEvents) { parts.line = events }
  hangUp() { parts.hungUp += 1 }
} }))
vi.mock('./behind', () => ({ Behind: class {
  constructor(_thread: string, _agent: string, events: BehindEvents) { parts.behind = events }
  close() {}
} }))

const MINUTE = 60_000
beforeEach(async () => {
  vi.useFakeTimers()
  parts.hungUp = parts.closed = 0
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
