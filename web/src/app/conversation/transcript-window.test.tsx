// @vitest-environment happy-dom
//
// The transcript window over a faked layout: happy-dom lays nothing out, so each test says how tall
// the scroller and its rows are, and what the window mounts follows from that.

import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { RouterProvider, createMemoryHistory, createRootRoute, createRouter } from '@tanstack/react-router'
import { MotionGlobalConfig } from 'motion/react'
import { act, useSyncExternalStore } from 'react'
import { type Root, createRoot } from 'react-dom/client'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { type TranscriptItem } from './transcript-items'
import { TranscriptWindow, useDetailShown, useTranscriptState } from './transcript-window'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })
// happy-dom never finishes an animation, and a row that fades in leaves one to cancel.
MotionGlobalConfig.skipAnimations = true

const SCROLLER = 901
const ROW = 48
let rootNode: Root | null = null
let host: HTMLDivElement | null = null
const restore: (() => void)[] = []

/** A layout: the scroller is `SCROLLER` high, every list item `ROW`, the scroll height the list's height. */
function layout(width = 1030) {
  const proto = HTMLElement.prototype
  const define = (name: string, get: (this: HTMLElement) => number) => {
    const before = Object.getOwnPropertyDescriptor(proto, name)
    Object.defineProperty(proto, name, { configurable: true, get })
    restore.push(() => { if (before) Object.defineProperty(proto, name, before); else delete (proto as unknown as Record<string, unknown>)[name] })
  }
  const size = (el: HTMLElement) => (el.hasAttribute('data-index') ? ROW : el.classList.contains('overflow-y-auto') ? SCROLLER : 0)
  define('offsetHeight', function () { return size(this) })
  define('clientHeight', function () { return size(this) })
  define('offsetWidth', () => width)
  define('clientWidth', () => width)
  define('scrollHeight', function () { return Number(this.querySelector('ol')?.style.height.replace('px', '')) || 0 })
}

const extra = (key: string, text = key): TranscriptItem => ({ key, type: 'extra', ordinals: [], node: <p>{text}</p> })
const many = (count: number) => Array.from({ length: count }, (_, index) => extra(`row-${index}`, `row ${index}`))

function Probe({ items, render }: { items: TranscriptItem[]; render?: (item: TranscriptItem) => React.ReactNode }) {
  const state = useTranscriptState('t1')
  useSyncExternalStore(state.subscribe, state.version)
  return <TranscriptWindow items={items} renderItem={render ?? ((item) => (item.type === 'extra' ? item.node : null))}
    history={undefined} threadId="t1" state={state} />
}

async function show(items: TranscriptItem[], render?: (item: TranscriptItem) => React.ReactNode) {
  const router = createRouter({
    routeTree: createRootRoute({ component: () => <QueryClientProvider client={new QueryClient()}><Probe items={items} render={render} /></QueryClientProvider> }),
    history: createMemoryHistory({ initialEntries: ['/'] }),
  })
  host = document.createElement('div')
  document.body.append(host)
  rootNode = createRoot(host)
  const target = rootNode
  await act(async () => { target.render(<RouterProvider router={router} />) })
  await act(async () => { await new Promise((resolve) => setTimeout(resolve, 20)) })
  return host
}

const mounted = () => host?.querySelectorAll('li[data-index]').length ?? 0
const scroller = () => host!.querySelector<HTMLDivElement>('.overflow-y-auto')!

beforeEach(() => { vi.stubGlobal('ResizeObserver', class { observe() {} unobserve() {} disconnect() {} }) })
afterEach(() => {
  act(() => rootNode?.unmount())
  host?.remove()
  rootNode = null
  host = null
  restore.splice(0).forEach((undo) => undo())
  vi.unstubAllGlobals()
})

describe('TranscriptWindow', () => {
  it('a 580-item list mounts at most 60 rows at 1030×901', async () => {
    layout()
    await show(many(580))
    expect(mounted()).toBeGreaterThan(0)
    expect(mounted()).toBeLessThanOrEqual(60)
  })

  it('draws every item when nothing can be laid out', async () => {
    await show(many(30))
    expect(host!.querySelectorAll('li[data-index]')).toHaveLength(30)
  })

  it('starts at the end and mounts the last item, then the first after scrolling to the top', async () => {
    layout()
    await show(many(580))
    // The browser says the scroll happened; happy-dom does not.
    expect(scroller().scrollTop).toBe(scroller().scrollHeight - SCROLLER)
    await act(async () => { scroller().dispatchEvent(new Event('scroll')) })
    expect(host!.textContent).toContain('row 579')
    expect(host!.textContent).not.toContain('row 0 ')
    scroller().scrollTop = 0
    await act(async () => { scroller().dispatchEvent(new Event('scroll')) })
    expect(host!.textContent).toContain('row 0')
    expect(host!.textContent).not.toContain('row 579')
  })

  it('draws nothing for no items', async () => {
    layout()
    await show([])
    expect(mounted()).toBe(0)
  })

  it('keeps an expanded detail after its row is unmounted and mounted again', async () => {
    layout()
    function Detail() {
      const [shown, set] = useDetailShown('step-1')
      return <button type="button" aria-expanded={shown} onClick={() => set(!shown)}>detail</button>
    }
    const items = [extra('first'), ...many(300)]
    items[0] = { key: 'first', type: 'extra', ordinals: [], node: <Detail /> }
    await show(items)
    scroller().scrollTop = 0
    await act(async () => { scroller().dispatchEvent(new Event('scroll')) })
    const button = () => host!.querySelector<HTMLButtonElement>('button[aria-expanded]')
    await act(async () => button()?.click())
    expect(button()?.getAttribute('aria-expanded')).toBe('true')
    scroller().scrollTop = 20_000
    await act(async () => { scroller().dispatchEvent(new Event('scroll')) })
    expect(button()).toBeNull()
    scroller().scrollTop = 0
    await act(async () => { scroller().dispatchEvent(new Event('scroll')) })
    expect(button()?.getAttribute('aria-expanded')).toBe('true')
  })
})
