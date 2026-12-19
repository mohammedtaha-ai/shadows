// @vitest-environment happy-dom
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { StrictMode, act, useEffect } from 'react'
import { type Root, createRoot } from 'react-dom/client'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { historyKey, type History, type ThreadEntry } from '@/api/threads'
import { entryPageOf } from '@/test/fake-daemon'
import { agentEntry, userEntry } from '@/test/contract-fixtures'
import { type EntryHistoryView, useEntryHistory } from './use-entry-history'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const row = (ordinal: number): ThreadEntry => ({ ...(ordinal % 2 ? userEntry : agentEntry)(`e${ordinal}`, `b${ordinal}`), ordinal })

let rows: ThreadEntry[]
let requests: string[]
let hold: Promise<void> | null
let signals: AbortSignal[]
let view: EntryHistoryView | undefined
let root: Root | null = null
let client: QueryClient

function Probe({ id }: { id: string }) {
  const value = useEntryHistory(id)
  useEffect(() => { view = value })
  return null
}

const render = (id = 't1', strict = false) => {
  root ??= createRoot(document.createElement('div'))
  const target = root
  const tree = <QueryClientProvider client={client}><Probe id={id} /></QueryClientProvider>
  act(() => target.render(strict ? <StrictMode>{tree}</StrictMode> : tree))
}
const settle = () => act(async () => { await new Promise(resolve => setTimeout(resolve, 60)) })
const cached = () => client.getQueryData<History>(historyKey('t1'))!

beforeEach(() => {
  rows = Array.from({ length: 450 }, (_, index) => row(index + 1))
  requests = []
  signals = []
  hold = null
  view = undefined
  client = new QueryClient()
  vi.stubGlobal('fetch', async (request: Request) => {
    const url = new URL(request.url)
    requests.push([...url.searchParams].map(([name, value]) => `${name}=${value}`).sort().join('&'))
    signals.push(request.signal)
    await hold
    return Response.json(entryPageOf(rows, url.searchParams))
  })
})

afterEach(() => {
  act(() => root?.unmount())
  root = null
  client.clear()
  vi.unstubAllGlobals()
})

describe('useEntryHistory', () => {
  it('reads the newest page once, then older pages one read per cursor', async () => {
    render('t1', true)
    await settle()
    expect(requests).toEqual(['limit=200'])
    expect(view?.data).toHaveLength(200)
    expect(view?.hasOlder).toBe(true)
    let release!: () => void
    hold = new Promise(resolve => { release = resolve })
    act(() => { void view?.loadOlder(); void view?.loadOlder() })
    expect(view?.loadingOlder).toBe(true)
    release()
    await settle()
    expect(requests).toEqual(['limit=200', 'before=251&limit=200'])
    expect(view?.data).toHaveLength(400)
    expect(view?.loadingOlder).toBe(false)
  })

  it('seeks outside the range with one window and returns to the head', async () => {
    render()
    await settle()
    await act(async () => view?.seek(10))
    expect(view?.hasNewer).toBe(true)
    expect(view?.data?.some(entry => entry.ordinal === 10)).toBe(true)
    // A target already shown reads nothing.
    requests.length = 0
    await act(async () => view?.seek(10))
    expect(requests).toEqual([])
    await act(async () => view?.returnToHead())
    expect(view?.hasNewer).toBe(false)
    expect(view?.data?.at(-1)?.ordinal).toBe(450)
  })

  it('walks newer pages from the end of an old window until the head', async () => {
    render()
    await settle()
    await act(async () => view?.seek(10))
    const guard = requests.length
    for (let step = 0; step < 5 && view?.hasNewer; step += 1) await act(async () => view?.loadNewer())
    expect(requests.slice(guard).every(request => request.startsWith('after='))).toBe(true)
    expect(view?.hasNewer).toBe(false)
    expect(view?.data?.at(-1)?.ordinal).toBe(450)
    expect(new Set(view?.data?.map(entry => entry.id)).size).toBe(view?.data?.length)
  })

  it('a failed move keeps the range and says why, and a retry clears it', async () => {
    render()
    await settle()
    vi.stubGlobal('fetch', async () => Response.json({ code: 'INTERNAL', message: 'down' }, { status: 500 }))
    await act(async () => view?.loadOlder())
    expect(view?.rangeError).not.toBeNull()
    expect(view?.data).toHaveLength(200)
    vi.stubGlobal('fetch', async (request: Request) => Response.json(entryPageOf(rows, new URL(request.url).searchParams)))
    await act(async () => view?.refetch())
    expect(view?.rangeError).toBeNull()
  })

  it('drops the read in the air when its last reader unmounts', async () => {
    render()
    await settle()
    let release!: () => void
    hold = new Promise(resolve => { release = resolve })
    act(() => { void view?.loadOlder() })
    await vi.waitFor(() => expect(requests).toHaveLength(2))
    act(() => root?.unmount())
    root = null
    release()
    await settle()
    expect(signals.at(-1)?.aborted).toBe(true)
    expect(cached().items).toHaveLength(200)
  })
})
