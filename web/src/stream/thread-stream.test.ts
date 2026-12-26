import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { FakeSource } from '@/test/fake-event-source'
import { fakeChoices } from '@/test/contract-fixtures'
import { type Notice, type Options, type PageLike, ThreadStream } from './thread-stream'

function harness(options: Partial<Options> = {}) {
  const sources: FakeSource[] = []
  const applied: number[] = []
  const stream = new ThreadStream({
    url: (after) => `http://daemon/api/subscribe?thread_id=t&after=${after}`,
    connect: (url) => {
      const source = new FakeSource(url)
      sources.push(source)
      return source
    },
    onDurable: (event) => applied.push(event.seq),
    ...options,
  })
  const current = (): FakeSource => {
    const source = sources[sources.length - 1]
    if (source === undefined) throw new Error('no connection was opened')
    return source
  }
  return { stream, sources, applied, current }
}

const afterOf = (source: FakeSource) => source.param('after')

beforeEach(() => vi.useFakeTimers())
afterEach(() => vi.useRealTimers())

describe('ThreadStream', () => {
  it('applies a durable event replayed after a reconnect only once', () => {
    const { stream, applied, current } = harness()
    stream.start()
    current().durable(1)
    current().durable(2)
    current().fail()
    vi.runOnlyPendingTimers()
    // A daemon that resends from an older cursor must not double-apply.
    current().durable(2)
    current().durable(3)

    expect(applied).toEqual([1, 2, 3])
    expect(stream.getState().lastSeq).toBe(3)
  })

  it('reconnects after the latest applied seq, not the one it started from', () => {
    const { stream, sources, current } = harness({ after: 4 })
    stream.start()
    expect(afterOf(current())).toBe('4')
    current().durable(5)
    current().durable(6)
    current().emit('fatal', 'journal read failed')
    expect(stream.getState().connection).toBe('reconnecting')
    vi.runOnlyPendingTimers()

    expect(sources).toHaveLength(2)
    expect(sources[0]?.closed).toBe(true)
    expect(afterOf(current())).toBe('6')
  })

  it('resubscribes at once from lastSeq when the daemon says it lagged', () => {
    const { stream, sources, current } = harness()
    stream.start()
    current().durable(1)
    current().caughtUp(1)
    current().emit('delta', JSON.stringify({ op: 'a', text: 'partial' }))
    current().emit('lagged')

    // No timer ran: a lag is not a failure and is not backed off.
    expect(sources).toHaveLength(2)
    expect(sources[0]?.closed).toBe(true)
    expect(afterOf(current())).toBe('1')
    expect(stream.getState().connection).toBe('reconnecting')
    // Dropped deltas are never resent, so the gapped text is not kept.
    expect(stream.getState().streaming).toEqual({})
  })

  it("keeps each operation's streamed text apart", () => {
    const { stream, current } = harness()
    stream.start()
    current().emit('delta', JSON.stringify({ op: 'a', text: 'Hel' }))
    current().emit('delta', JSON.stringify({ op: 'b', text: 'other' }))
    current().emit('delta', JSON.stringify({ op: 'a', text: 'lo' }))

    expect(stream.getState().streaming).toEqual({ a: 'Hello', b: 'other' })
  })

  // A browser hands buffered deltas over in one task; one notice per delta
  // re-rendered the whole conversation for each, and froze the page.
  it('tells its subscribers once for a burst of deltas, with the text kept at once', () => {
    const { stream, current } = harness()
    stream.start()
    current().caughtUp(0)
    let heard = 0
    stream.subscribe(() => (heard += 1))
    for (let i = 0; i < 100; i += 1) current().emit('delta', JSON.stringify({ op: 'a', text: 'x' }))

    expect(stream.getState().streaming).toEqual({ a: 'x'.repeat(100) })
    expect(heard).toBe(0)
    vi.runOnlyPendingTimers()
    expect(heard).toBe(1)
    vi.runOnlyPendingTimers()
    expect(heard).toBe(1)
  })

  // Drawing a long reply costs more than the gap between two deltas.
  it('draws a long reply a few times a second, and what ends it at once', () => {
    const { stream, current } = harness()
    stream.start()
    current().caughtUp(0)
    current().emit('delta', JSON.stringify({ op: 'a', text: 'x'.repeat(40_000) }))
    vi.runOnlyPendingTimers()
    let heard = 0
    stream.subscribe(() => (heard += 1))
    for (let i = 0; i < 100; i += 1) {
      current().emit('delta', JSON.stringify({ op: 'a', text: 'x' }))
      vi.advanceTimersByTime(20)
    }
    // Two seconds of deltas.
    expect(heard).toBeLessThanOrEqual(8)
    heard = 0
    current().emit('delta', JSON.stringify({ op: 'a', text: 'x' }))
    current().durable(1)
    vi.advanceTimersByTime(0)
    expect(heard).toBe(1)
  })

  it('tells its subscribers once for a replayed burst of durable events', () => {
    const seen: number[] = []
    const { stream, current } = harness({ onDurable: (event) => seen.push(event.seq) })
    stream.start()
    let heard = 0
    stream.subscribe(() => (heard += 1))
    for (let seq = 1; seq <= 500; seq += 1) current().durable(seq)

    expect(seen).toHaveLength(500)
    expect(stream.getState().lastSeq).toBe(500)
    expect(heard).toBe(0)
    vi.runOnlyPendingTimers()
    expect(heard).toBe(1)
  })

  it('a frame after deltas tells its subscribers at once, and the deltas with it', () => {
    const { stream, current } = harness()
    stream.start()
    current().caughtUp(0)
    let heard = 0
    stream.subscribe(() => (heard += 1))
    current().emit('delta', JSON.stringify({ op: 'a', text: 'done' }))
    current().emit('turn-end', JSON.stringify({ op: 'a', subtype: 'success', stop_reason: 'end_turn' }))

    expect(heard).toBe(1)
    expect(stream.getState().streaming).toEqual({})
    vi.runOnlyPendingTimers()
    expect(heard).toBe(1)
  })

  it("clears an operation's streamed text and label at its turn end", () => {
    const { stream, current } = harness()
    stream.start()
    current().emit('delta', JSON.stringify({ op: 'a', text: 'done' }))
    current().emit('meta', JSON.stringify({ op: 'a', label: 'system/init' }))
    current().emit('delta', JSON.stringify({ op: 'b', text: 'still going' }))
    current().emit(
      'turn-end',
      JSON.stringify({ op: 'a', subtype: 'success', stop_reason: 'end_turn' }),
    )

    const state = stream.getState()
    expect(state.streaming).toEqual({ b: 'still going' })
    expect(state.labels).toEqual({})
    expect(state.lastTurnEnd).toEqual({ op: 'a', subtype: 'success', stopReason: 'end_turn' })
  })

  it('is loading history until caught-up, then live', () => {
    const caughtUpAt: number[] = []
    const { stream, current } = harness({ onCaughtUp: (seq) => caughtUpAt.push(seq) })
    stream.start()
    current().durable(1)
    expect(stream.getState()).toMatchObject({ connection: 'connecting', caughtUp: false })
    current().caughtUp(1)

    expect(stream.getState()).toMatchObject({ connection: 'live', caughtUp: true })
    expect(caughtUpAt).toEqual([1])
  })

  it('backs off with a cap, gives up after maxFailures, and retry() starts over', () => {
    const { stream, sources, current } = harness({
      baseDelayMs: 100,
      maxDelayMs: 300,
      maxFailures: 4,
    })
    stream.start()
    const waits: number[] = []
    for (let failure = 1; failure <= 4; failure += 1) {
      current().fail()
      const opened = sources.length
      let waited = 0
      while (sources.length === opened) {
        vi.advanceTimersByTime(50)
        waited += 50
      }
      waits.push(waited)
    }
    expect(waits).toEqual([100, 200, 300, 300])

    current().fail()
    expect(stream.getState().connection).toBe('failed')
    vi.advanceTimersByTime(60_000)
    expect(sources).toHaveLength(5)

    stream.retry()
    expect(sources).toHaveLength(6)
    expect(stream.getState().connection).toBe('connecting')
  })

  it('stops reconnecting once closed', () => {
    const { stream, sources, current } = harness()
    stream.start()
    current().fail()
    stream.close()
    vi.advanceTimersByTime(60_000)

    expect(sources).toHaveLength(1)
    expect(sources[0]?.closed).toBe(true)
  })

  it('fails without retrying on a frame it cannot read', () => {
    const { stream, sources, current } = harness()
    stream.start()
    current().emit('durable', '{"seq":"one"}')
    vi.advanceTimersByTime(60_000)

    expect(stream.getState().connection).toBe('failed')
    expect(stream.getState().problem).toMatch(/malformed `durable` frame/)
    expect(sources).toHaveLength(1)
  })

  it('ignores whatever a replaced connection still delivers', () => {
    const { stream, sources, applied, current } = harness()
    stream.start()
    const old = current()
    old.emit('lagged')
    expect(sources).toHaveLength(2)

    // Frames still queued on the closed source, then its closing error.
    old.durable(1)
    old.emit('delta', JSON.stringify({ op: 'a', text: 'stale' }))
    old.fail()
    vi.advanceTimersByTime(60_000)

    expect(applied).toEqual([])
    expect(stream.getState().lastSeq).toBe(0)
    expect(stream.getState().streaming).toEqual({})
    // The late error neither counted as a failure nor opened a third connection.
    expect(sources).toHaveLength(2)
    expect(stream.getState().problem).toBeNull()
  })

  it('earns back its failure budget at every caught-up', () => {
    const { stream, current } = harness({ maxFailures: 1 })
    stream.start()
    for (let round = 0; round < 3; round += 1) {
      current().fail()
      expect(stream.getState().connection).toBe('reconnecting')
      vi.runOnlyPendingTimers()
      current().caughtUp(0)
      expect(stream.getState().connection).toBe('live')
    }
  })

  it('hands on usage and options frames as notices', () => {
    const notices: Notice[] = []
    const { stream, current } = harness({ onNotice: (n) => notices.push(n) })
    stream.start()
    current().emit(
      'usage',
      JSON.stringify({ thread_id: 't', context_used: 5, context_window: 10, limits: null }),
    )
    current().emit('options', JSON.stringify({ thread_id: 't', choices: fakeChoices }))
    expect(notices.map((n) => n.type)).toEqual(['usage', 'options'])
    expect(notices[1]).toEqual({ type: 'options', choices: fakeChoices })
  })

  it('hands on a commands frame as a notice', () => {
    const notices: Notice[] = []
    const { stream, current } = harness({ onNotice: (n) => notices.push(n) })
    stream.start()
    const commands = [{ name: 'compact', description: 'Clear history', hint: null }]
    current().emit('commands', JSON.stringify({ thread_id: 't', commands }))
    expect(notices).toEqual([{ type: 'commands', commands }])
  })

  it('lets go of its connection while the page is hidden and resumes after its seq', () => {
    const page = fakePage()
    const { stream, sources, current } = harness({ page, hiddenGraceMs: 1_000 })
    stream.start()
    current().durable(1)
    current().caughtUp(1)
    current().emit('delta', JSON.stringify({ op: 'a', text: 'partial' }))

    page.show('hidden')
    vi.advanceTimersByTime(999)
    expect(sources[0]?.closed).toBe(false)
    vi.advanceTimersByTime(1)
    expect(sources[0]?.closed).toBe(true)
    expect(sources).toHaveLength(1)
    expect(stream.getState().streaming).toEqual({})

    page.show('visible')
    expect(sources).toHaveLength(2)
    expect(afterOf(current())).toBe('1')
    expect(stream.getState().connection).toBe('reconnecting')

    stream.close()
    page.show('hidden')
    vi.advanceTimersByTime(60_000)
    page.show('visible')
    expect(sources).toHaveLength(2)
  })

  // A pane whose visibility flickers reconnected and refetched at every flicker.
  it('keeps its connection when the page is shown again within the grace', () => {
    const page = fakePage()
    const { stream, sources, current } = harness({ page, hiddenGraceMs: 1_000 })
    stream.start()
    current().durable(1)
    current().caughtUp(1)
    current().emit('delta', JSON.stringify({ op: 'a', text: 'partial' }))
    vi.runOnlyPendingTimers()
    let heard = 0
    stream.subscribe(() => (heard += 1))

    for (let flicker = 0; flicker < 5; flicker += 1) {
      page.show('hidden')
      vi.advanceTimersByTime(900)
      page.show('visible')
    }
    vi.advanceTimersByTime(60_000)

    expect(sources).toHaveLength(1)
    expect(sources[0]?.closed).toBe(false)
    expect(heard).toBe(0)
    expect(stream.getState()).toMatchObject({ connection: 'live', streaming: { a: 'partial' } })
  })

  it('close() during the grace cancels it', () => {
    const page = fakePage()
    const { stream, sources } = harness({ page, hiddenGraceMs: 1_000 })
    stream.start()
    let heard = 0
    stream.subscribe(() => (heard += 1))

    page.show('hidden')
    stream.close()
    expect(sources[0]?.closed).toBe(true)
    vi.advanceTimersByTime(60_000)

    expect(heard).toBe(0)
    expect(vi.getTimerCount()).toBe(0)
  })

  it('lets go after 5 seconds hidden by default', () => {
    const page = fakePage()
    const { stream, sources } = harness({ page })
    stream.start()
    page.show('hidden')
    vi.advanceTimersByTime(4_999)
    expect(sources[0]?.closed).toBe(false)
    vi.advanceTimersByTime(1)
    expect(sources[0]?.closed).toBe(true)
  })

  it('opens nothing while started on a hidden page', () => {
    const page = fakePage('hidden')
    const { stream, sources } = harness({ page })
    stream.start()
    expect(sources).toHaveLength(0)
    page.show('visible')
    expect(sources).toHaveLength(1)
  })
})

function fakePage(initial = 'visible'): PageLike & { show: (state: string) => void } {
  const listeners = new Set<() => void>()
  const page = {
    visibilityState: initial,
    addEventListener: (_: 'visibilitychange', listener: () => void) => listeners.add(listener),
    removeEventListener: (_: 'visibilitychange', listener: () => void) => listeners.delete(listener),
    show: (state: string) => {
      page.visibilityState = state
      for (const listener of listeners) listener()
    },
  }
  return page
}

describe('ThreadStream tool and todos frames', () => {
  const tool = (id: string, status: string) =>
    JSON.stringify({
      op: 'op-1', id, tool: null, kind: 'execute', title: id, target: null, lines: null,
      status, started_at: '2026-10-31T10:00:00Z',
    })
  const todos = (content: string) =>
    JSON.stringify({ op: 'op-1', entries: [{ content, status: 'pending' }] })

  it('keeps the latest tool frame per call and the latest list per turn, past turn-end', () => {
    const { stream, current } = harness()
    stream.start()
    current().emit('tool', tool('c1', 'pending'))
    current().emit('tool', tool('c1', 'completed'))
    current().emit('tool', tool('c2', 'pending'))
    current().emit('todos', todos('one'))
    current().emit('todos', todos('two'))
    current().emit('turn-end', JSON.stringify({ op: 'op-1', subtype: 'success', stop_reason: null }))
    const state = stream.getState()
    expect(Object.keys(state.tools)).toEqual(['c1', 'c2'])
    expect(state.tools.c1?.status).toBe('completed')
    expect(state.todos['op-1']?.[0]?.content).toBe('two')
  })

  it('clears tools and todos on a break and on lagged', () => {
    const { stream, current } = harness()
    stream.start()
    current().emit('tool', tool('c1', 'pending'))
    current().emit('todos', todos('one'))
    current().emit('lagged')
    expect(stream.getState().tools).toEqual({})
    expect(stream.getState().todos).toEqual({})
    current().emit('tool', tool('c1', 'pending'))
    current().emit('todos', todos('one'))
    current().fail()
    expect(stream.getState().tools).toEqual({})
    expect(stream.getState().todos).toEqual({})
  })
})
