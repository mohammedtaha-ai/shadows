// @vitest-environment happy-dom
//
// Where the transcript is scrolled, over a faked layout (happy-dom lays nothing out): the reader
// pinned to the end or detached from it, the position held across a prepend, the next range
// loaded near an edge, a link landing inside a folded box.

import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { RouterProvider, createMemoryHistory, createRootRoute, createRouter } from '@tanstack/react-router'
import { MotionGlobalConfig } from 'motion/react'
import { act, useEffect, useState, useSyncExternalStore } from 'react'
import { type Root, createRoot } from 'react-dom/client'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { Row, ToolStep } from './activity-rows'
import { boxKeys, transcriptItems, type TranscriptItem, type TurnBlock } from './transcript-items'
import { TranscriptWindow, useTranscriptState } from './transcript-window'
import type { EntryHistoryView } from './use-entry-history'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })
// happy-dom never finishes an animation, and a row that fades in leaves one to cancel.
MotionGlobalConfig.skipAnimations = true

const VIEW = 500
const ROW = 48
let rootNode: Root | null = null
let host: HTMLDivElement | null = null
const restore: (() => void)[] = []

function layout(view = VIEW) {
  const proto = HTMLElement.prototype
  const define = (name: string, get: (this: HTMLElement) => number) => {
    const before = Object.getOwnPropertyDescriptor(proto, name)
    Object.defineProperty(proto, name, { configurable: true, get })
    restore.push(() => { if (before) Object.defineProperty(proto, name, before); else delete (proto as unknown as Record<string, unknown>)[name] })
  }
  const size = (el: HTMLElement) => (el.hasAttribute('data-index') ? ROW : el.classList.contains('overflow-y-auto') ? view : 0)
  define('offsetHeight', function () { return size(this) })
  define('clientHeight', function () { return size(this) })
  define('offsetWidth', () => 1030)
  define('clientWidth', () => 1030)
  define('scrollHeight', function () { return Number(this.querySelector('ol')?.style.height.replace('px', '')) || 0 })
}

const extra = (key: string): TranscriptItem => ({ key, type: 'extra', ordinals: [], node: <p>{key}</p> })
const step = (n: number): ToolStep => ({
  key: `s${n}`, callId: `c${n}`, ordinal: n, tool: 'Read', kind: 'read', title: `Read ${n}`, sentence: null, target: null,
  lines: null, status: 'completed', added: null, removed: null, diff: null, error: null, startedAt: null, finishedAt: null,
})
const bigBox = (): TurnBlock => {
  const row: Row = { kind: 'tools', key: 'tools-1', steps: Array.from({ length: 90 }, (_, i) => step(i + 1)) }
  return { kind: 'turn', key: 'turn-tools-1', inside: [row], ordinals: row.steps.map((s) => s.ordinal ?? 0), summary: { notices: [], tools: 90 }, live: false }
}

interface Setup { blocks?: TurnBlock[]; extras: () => TranscriptItem[]; history?: EntryHistoryView; onMissing?: (missing: boolean) => void }
let push: ((extras: TranscriptItem[]) => void) | null = null
let pushHistory: ((history: EntryHistoryView) => void) | null = null
let seenDetached = false
let jumpNow: (() => void) | null = null

function Detached({ detached, jump }: { detached: boolean; jump: () => void }) {
  useEffect(() => { seenDetached = detached; jumpNow = jump })
  return <i data-detached={String(detached)} />
}

function Probe({ setup }: { setup: Setup }) {
  const state = useTranscriptState('t1')
  useSyncExternalStore(state.subscribe, state.version)
  const [extras, setExtras] = useState(setup.extras)
  const [history, setHistory] = useState(setup.history)
  useEffect(() => { push = setExtras; pushHistory = setHistory }, [setExtras, setHistory])
  const items = transcriptItems((setup.blocks ?? []).map((block) => block), extras, {
    isOpen: (block) => state.choice(boxKeys(block)) ?? block.live,
  })
  return <TranscriptWindow items={items} renderItem={(item) => (item.type === 'extra' ? item.node
    : item.type === 'turn-member' ? <span data-ordinals={item.ordinals.join(',')}>{item.key}</span> : <span>{item.key}</span>)}
    history={history} threadId="t1" state={state} unavailable={setup.onMissing}
    overlay={({ detached, jump }) => <Detached detached={detached} jump={jump} />} />
}

async function show(setup: Setup, hash = '') {
  const router = createRouter({
    routeTree: createRootRoute({ component: () => <QueryClientProvider client={new QueryClient()}><Probe setup={setup} /></QueryClientProvider> }),
    history: createMemoryHistory({ initialEntries: [`/${hash}`] }),
  })
  host = document.createElement('div')
  document.body.append(host)
  rootNode = createRoot(host)
  const target = rootNode
  await act(async () => { target.render(<RouterProvider router={router} />) })
  await act(async () => { await new Promise((resolve) => setTimeout(resolve, 30)) })
}

const scroller = () => host!.querySelector<HTMLDivElement>('.overflow-y-auto')!
const scrollTo = async (top: number) => {
  scroller().scrollTop = top
  await act(async () => { scroller().dispatchEvent(new Event('scroll')) })
}
const list = (count: number, prefix = 'row') => Array.from({ length: count }, (_, i) => extra(`${prefix}-${i}`))

beforeEach(() => {
  seenDetached = false
  jumpNow = null
  vi.stubGlobal('ResizeObserver', class { observe() {} unobserve() {} disconnect() {} })
})
afterEach(() => {
  vi.useRealTimers()
  act(() => rootNode?.unmount())
  host?.remove()
  rootNode = null
  host = null
  push = null
  pushHistory = null
  restore.splice(0).forEach((undo) => undo())
  vi.unstubAllGlobals()
})

describe('useMessageFollow', () => {
  it('is pinned within 47 px of the end and detached at 48', async () => {
    layout()
    await show({ extras: () => list(200) })
    const total = scroller().scrollHeight
    await scrollTo(total - VIEW - 47)
    expect(seenDetached).toBe(false)
    await scrollTo(total - VIEW - 48)
    expect(seenDetached).toBe(true)
  })

  it('follows an appended row only while pinned', async () => {
    layout()
    await show({ extras: () => list(200) })
    const before = scroller().scrollHeight
    await act(async () => push?.(list(201)))
    expect(scroller().scrollTop).toBe(scroller().scrollHeight - VIEW)
    expect(scroller().scrollHeight).toBeGreaterThan(before)
    await scrollTo(3000)
    const held = scroller().scrollTop
    await act(async () => push?.(list(202)))
    expect(scroller().scrollTop).toBe(held)
  })

  it('keeps the first visible row where it was when older rows arrive', async () => {
    layout()
    const loadOlder = vi.fn(async () => {})
    const history = { data: [], hasOlder: true, hasNewer: false, loadingOlder: false, loadOlder } as unknown as EntryHistoryView
    await show({ extras: () => list(100, 'b'), history })
    await scrollTo(100)
    expect(loadOlder).toHaveBeenCalledTimes(1)
    // The row the reader was looking at, and how far below the top of the view it sat.
    const place = (text: string) => {
      const row = [...host!.querySelectorAll<HTMLElement>('li[data-index]')].find((li) => li.textContent === text)
      return row === undefined ? null : Number(/translateY\((-?\d+)px\)/.exec(row.style.transform)?.[1]) - scroller().scrollTop
    }
    const name = host!.querySelector('li[data-index]')?.textContent ?? ''
    const before = place(name)
    expect(before).not.toBeNull()
    await act(async () => push?.([...list(20, 'a'), ...list(100, 'b')]))
    expect(place(name)).toBe(before)
  })

  it('loads nothing from a layout that has no size', async () => {
    const loadOlder = vi.fn(async () => {})
    const history = { data: [], hasOlder: true, hasNewer: false, loadingOlder: false, loadOlder } as unknown as EntryHistoryView
    await show({ extras: () => list(10), history })
    await act(async () => { scroller().dispatchEvent(new Event('scroll')) })
    expect(loadOlder).not.toHaveBeenCalled()
  })

  it('opens a folded box a link points into and mounts the row that holds it', async () => {
    layout()
    await show({ blocks: [bigBox()], extras: () => list(30) }, '#entry-60')
    await vi.waitFor(() => expect(host!.querySelector('[data-ordinals*="60"]')).not.toBeNull())
    expect(seenDetached).toBe(true)
  })

  it('says a link to a message the thread does not hold is unavailable, and asks once', async () => {
    layout()
    const seek = vi.fn(async () => {})
    const history = { data: [], hasOlder: false, hasNewer: false, seek } as unknown as EntryHistoryView
    const onMissing = vi.fn()
    await show({ extras: () => list(5), history, onMissing }, '#entry-999')
    await act(async () => { await new Promise((resolve) => setTimeout(resolve, 30)) })
    expect(seek).toHaveBeenCalledTimes(1)
    expect(onMissing).toHaveBeenLastCalledWith(true)
  })

  describe('a link to a permission request', () => {
    const asked = (id: string, ordinal: number) => ({ id: `e${ordinal}`, ordinal, kind: 'PermissionAsked', card: { request_id: id } })
    const said = (ordinal: number) => ({ id: `e${ordinal}`, ordinal, kind: 'UserMessage', card: null })
    const card = (id: string, ordinal: number, key = `asked-${id}`): TranscriptItem => ({ key, type: 'extra', ordinals: [ordinal],
      node: <div id={`entry-${ordinal}`}><section tabIndex={-1} data-permission-request={id}>{id}</section></div> })
    const read = (data: unknown[] | undefined, more: Partial<EntryHistoryView> = {}) =>
      ({ data, hasOlder: false, hasNewer: false, loadingOlder: false, ...more }) as unknown as EntryHistoryView
    const holder = () => document.activeElement?.getAttribute('data-permission-request') ?? null
    // Far under the 5 s after which a command that never settles is dropped.
    const soon = (check: () => void) => vi.waitFor(check, { timeout: 1500 })

    it.each([
      ['alone in a thread that fits its view', 0],
      ['above more than one view of messages', 35],
    ])('puts the keyboard on the request %s', async (_, after) => {
      layout()
      await show({ extras: () => [card('r1', 1), ...list(after)], history: read([asked('r1', 1)]) }, '#permission-r1')
      await soon(() => expect(holder()).toBe('r1'))
    })

    it('does not wait for a scroll that never settles, as in a list with nothing to scroll', async () => {
      layout()
      // The list settles a scroll frame by frame; with none, its command stays open.
      vi.stubGlobal('requestAnimationFrame', () => 0)
      await show({ extras: () => [card('r1', 1)], history: read([asked('r1', 1)]) }, '#permission-r1')
      expect(holder()).toBe('r1')
    })

    it('chooses the request it names among several', async () => {
      layout()
      await show({ extras: () => [card('r1', 1), ...list(40), card('r2', 2)], history: read([asked('r1', 1), asked('r2', 2)]) }, '#permission-r2')
      await soon(() => {
        // This list does scroll, which a browser reports and happy-dom does not.
        act(() => { scroller().dispatchEvent(new Event('scroll')) })
        expect(holder()).toBe('r2')
      })
    })

    it('keeps the keyboard on a request whose row is drawn anew, until the person acts', async () => {
      layout()
      await show({ extras: () => [card('r1', 1)], history: read([asked('r1', 1)]) }, '#permission-r1')
      await soon(() => expect(holder()).toBe('r1'))
      await act(async () => push?.([card('r1', 1, 'in-a-turn')]))
      await soon(() => expect(holder()).toBe('r1'))
      window.dispatchEvent(new Event('pointerdown'))
      await act(async () => push?.([card('r1', 1, 'in-another')]))
      expect(holder()).toBeNull()
    })

    it.each(['keydown', 'pointerdown', 'wheel'])('leaves the keyboard alone after a %s while the thread loads', async (name) => {
      layout()
      await show({ extras: () => [], history: read(undefined) }, '#permission-r1')
      window.dispatchEvent(new Event(name))
      await act(async () => { push?.([card('r1', 1)]); pushHistory?.(read([asked('r1', 1)])) })
      await act(async () => { await new Promise((resolve) => setTimeout(resolve, 200)) })
      expect(host!.querySelector('[data-permission-request]')).not.toBeNull()
      expect(holder()).toBeNull()
    })

    it('looks behind the first range, and lands once the request is read', async () => {
      layout()
      const loadOlder = vi.fn(async () => {
        await Promise.resolve()
        push?.([card('r1', 1), ...list(5)])
        pushHistory?.(read([asked('r1', 1), said(9)], { hasOlder: true, loadOlder }))
      })
      await show({ extras: () => list(5), history: read([said(9)], { hasOlder: true, loadOlder }) }, '#permission-r1')
      await soon(() => expect(holder()).toBe('r1'))
      expect(loadOlder).toHaveBeenCalledTimes(1)
    })

    it('gives up after a few ranges and says the request is not there', async () => {
      layout()
      const onMissing = vi.fn()
      let first = 90
      const loadOlder = vi.fn(async () => { await Promise.resolve(); first -= 10; pushHistory?.(read([said(first)], { hasOlder: true, loadOlder })) })
      await show({ extras: () => list(5), history: read([said(first)], { hasOlder: true, loadOlder }), onMissing }, '#permission-gone')
      await soon(() => expect(onMissing).toHaveBeenLastCalledWith(true))
      await act(async () => { await new Promise((resolve) => setTimeout(resolve, 50)) })
      expect(loadOlder).toHaveBeenCalledTimes(4)
    })
  })

  describe('a return to the live end', () => {
    // A browser says a scroll happened after each one; happy-dom does not.
    const frames = (ms: number) => act(async () => {
      for (let at = 0; at < ms; at += 16) {
        await vi.advanceTimersByTimeAsync(16)
        host?.querySelector('.overflow-y-auto')?.dispatchEvent(new Event('scroll'))
      }
    })
    const start = async () => {
      layout()
      await show({ extras: () => list(200) })
      vi.useFakeTimers({ toFake: ['requestAnimationFrame', 'cancelAnimationFrame', 'performance'] })
      await scrollTo(2000)
      expect(seenDetached).toBe(true)
    }

    it('reactivates follow after the end moved while it ran', async () => {
      await start()
      act(() => { jumpNow?.() })
      await frames(100)
      await act(async () => push?.(list(230)))
      await frames(400)
      expect(scroller().scrollTop).toBe(scroller().scrollHeight - VIEW)
      expect(seenDetached).toBe(false)
      // Following again: a row that arrives is followed.
      await act(async () => push?.(list(231)))
      await frames(50)
      expect(scroller().scrollTop).toBe(scroller().scrollHeight - VIEW)
    })

    it('yields to the reader who scrolls, touches or types during it', async () => {
      for (const name of ['wheel', 'touchstart', 'keydown']) {
        await start()
        act(() => { jumpNow?.() })
        await frames(80)
        const moved = scroller().scrollTop
        expect(moved).toBeGreaterThan(2000)
        await act(async () => { scroller().dispatchEvent(new Event(name)) })
        await frames(400)
        expect(scroller().scrollTop).toBe(moved)
        expect(seenDetached).toBe(true)
        act(() => rootNode?.unmount())
        host?.remove()
        restore.splice(0).forEach((undo) => undo())
        vi.useRealTimers()
      }
    })

    it('does not move a thread the reader left behind', async () => {
      await start()
      act(() => { jumpNow?.() })
      await frames(40)
      act(() => rootNode?.unmount())
      // Nothing is left to scroll, and no frame of the jump runs against a thread that is gone.
      await frames(400)
      expect(host?.querySelector('.overflow-y-auto')).toBeNull()
    })
  })
})
