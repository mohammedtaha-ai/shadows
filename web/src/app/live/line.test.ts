import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { Line } from './line'

class Socket {
  static OPEN = 1
  static all: Socket[] = []
  readyState = 1
  sent: { event_type: string; call_id?: string }[] = []
  onopen = () => {}
  onclose = () => {}
  onmessage: (event: { data: string }) => void = () => {}
  constructor() { Socket.all.push(this) }
  send(text: string) { this.sent.push(JSON.parse(text)) }
  close() { this.readyState = 3 }
  says(event_type: string, more = {}) { this.onmessage({ data: JSON.stringify({ event_type, ...more }) }) }
  drops() { this.readyState = 3; this.onclose() }
}

const on = { ready: vi.fn(), audio: vi.fn(), interrupted: vi.fn(), words: vi.fn(), asks: vi.fn(), ended: vi.fn() }

beforeEach(() => { Socket.all = []; vi.useFakeTimers(); vi.stubGlobal('WebSocket', Socket); vi.clearAllMocks() })
afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals() })

function call() {
  const line = new Line({ id: 'c', socket: 'wss://voice' }, on)
  Socket.all[0].onopen()
  Socket.all[0].says('interaction.connected')
  return line
}

it('joins the same call again and delivers the answer written in between', async () => {
  const line = call()
  Socket.all[0].drops()
  line.answer('ask-1', 'ask_agent', { reply: 'Done' })
  line.hear('late')
  await vi.advanceTimersByTimeAsync(300)
  const [, again] = Socket.all
  again.onopen()
  again.says('interaction.connected')
  expect(again.sent.map(frame => frame.event_type)).toEqual(['interaction.connect', 'function_result'])
  expect(on.ended).not.toHaveBeenCalled()
})

it('ends with the reason when the limit is reached, and does not call again', async () => {
  call()
  Socket.all[0].says('error', { error: { code: 'rate_limit_exceeded', message: 'x' } })
  Socket.all[0].drops()
  await vi.advanceTimersByTimeAsync(5_000)
  expect(on.ended).toHaveBeenCalledWith(expect.stringContaining('limit'))
  expect(Socket.all).toHaveLength(1)
})
