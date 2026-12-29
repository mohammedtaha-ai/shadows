// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { Line } from './line'

class Socket {
  static OPEN = 1
  static all: Socket[] = []
  readyState = 1
  sent: { event_type: string; call_id?: string }[] = []
  onopen = () => {}
  onclose: (event: { reason: string }) => void = () => {}
  onmessage: (event: { data: string | ArrayBuffer }) => void = () => {}
  binaryType = 'blob'
  constructor() { Socket.all.push(this) }
  send(text: string) { this.sent.push(JSON.parse(text)) }
  close() { this.readyState = 3 }
  says(event_type: string, more = {}) { this.onmessage({ data: JSON.stringify({ event_type, ...more }) }) }
  drops(reason = '') { this.readyState = 3; this.onclose({ reason }) }
}

const on = { ready: vi.fn(), lost: vi.fn(), audio: vi.fn(), interrupted: vi.fn(), words: vi.fn(), said: vi.fn(), asks: vi.fn(), limit: vi.fn(), ended: vi.fn() }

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

it('says that the limit cut the call off, whichever way it is told, and does not call again', async () => {
  const error = { code: 'rate_limit_exceeded', message: 'x' }
  const ways: [(socket: Socket) => void, object][] = [
    [socket => { socket.says('error', { error }); socket.drops() }, error],
    [socket => { socket.says('error', { error }); socket.says('interaction.cancelled') }, error],
    [socket => socket.drops('You exceeded your current quota'), { message: 'You exceeded your current quota' }],
  ]
  for (const [cut, told] of ways) {
    Socket.all = []
    call()
    cut(Socket.all[0])
    await vi.advanceTimersByTimeAsync(5_000)
    expect(on.limit).toHaveBeenLastCalledWith(told)
    expect(Socket.all).toHaveLength(1)
  }
  expect(on.limit).toHaveBeenCalledTimes(3)
  expect(on.ended).not.toHaveBeenCalled()
})

/** Drops the newest socket and lets the next one be made. */
async function dropAndRejoin() {
  const count = Socket.all.length
  Socket.all.at(-1)!.drops()
  await vi.advanceTimersByTimeAsync(15_000)
  return Socket.all.length > count
}

it('keeps trying through half a minute without network, and joins at once when it is back', async () => {
  call()
  for (let times = 0; times < 5; times++) expect(await dropAndRejoin()).toBe(true)
  Socket.all.at(-1)!.drops()
  window.dispatchEvent(new Event('online'))
  expect(Socket.all).toHaveLength(7)
  expect(on.ended).not.toHaveBeenCalled()
})

it('gives up on a connection that is accepted and closed at once, and not on one that held', async () => {
  call()
  for (let times = 0; times < 8; times++) {
    await dropAndRejoin()
    Socket.all.at(-1)!.says('interaction.connected')
    await vi.advanceTimersByTimeAsync(11_000)
  }
  expect(on.ended).not.toHaveBeenCalled()
  while (await dropAndRejoin()) Socket.all.at(-1)!.says('interaction.connected')
  expect(on.ended).toHaveBeenCalledWith(expect.stringContaining('cut off'))
  expect(Socket.all.length).toBeLessThan(20)
})

it('forgets an error the call went on after', async () => {
  call()
  Socket.all[0].says('error', { error: { code: 'bad_input', message: 'x' } })
  Socket.all[0].says('output.audio.append', { data: 'aa' })
  expect(await dropAndRejoin()).toBe(true)
  expect(on.ended).not.toHaveBeenCalled()
})

it('plays binary frames in the order they came', () => {
  call()
  for (const data of ['one', 'two']) {
    Socket.all[0].onmessage({ data: new TextEncoder().encode(JSON.stringify({ event_type: 'output.audio.append', data })).buffer as ArrayBuffer })
  }
  expect(on.audio.mock.calls).toEqual([['one'], ['two']])
})
