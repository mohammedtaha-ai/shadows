import { QueryClient } from '@tanstack/react-query'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { headReadGeneration, historyKey, historyQuery, holdHistory, loadWindow, refreshProjected, syncHead, syncLoadedHead, type History } from './entry-history'
import type { ThreadEntry } from './threads'

const entry = (ordinal: number, extra: Partial<ThreadEntry> = {}) =>
  ({ id: `e${ordinal}`, ordinal, body: `b${ordinal}`, thread_id: 't', ...extra }) as ThreadEntry

let rows: ThreadEntry[]
let requests: string[]
let hold: Promise<void> | null

function slice(params: URLSearchParams) {
  const limit = Number(params.get('limit') ?? 200)
  const before = params.get('before'), after = params.get('after'), around = params.get('around')
  let from = Math.max(0, rows.length - limit)
  if (before !== null) from = Math.max(0, rows.findIndex(row => row.ordinal >= Number(before)) - limit)
  const end = before !== null ? rows.findIndex(row => row.ordinal >= Number(before)) : rows.length
  let items = rows.slice(from, end)
  if (after !== null) items = rows.filter(row => row.ordinal > Number(after)).slice(0, limit)
  if (around !== null) {
    const at = rows.findIndex(row => row.ordinal >= Number(around))
    items = rows.slice(Math.max(0, at - limit / 2), Math.max(0, at - limit / 2) + limit)
  }
  const first = items[0]?.ordinal, last = items.at(-1)?.ordinal
  return {
    items,
    has_older: first !== undefined && rows.some(row => row.ordinal < first),
    has_newer: last !== undefined && rows.some(row => row.ordinal > last),
    head_ordinal: rows.at(-1)?.ordinal ?? null,
  }
}

beforeEach(() => {
  rows = Array.from({ length: 1000 }, (_, index) => entry(index + 1))
  requests = []
  hold = null
  vi.spyOn(globalThis, 'fetch').mockImplementation(async input => {
    const url = new URL((input as Request).url)
    const single = url.pathname.match(/\/entries\/(e\d+)$/)
    if (single) return Response.json(rows.find(row => row.id === single[1]))
    requests.push([...url.searchParams].map(([k, v]) => `${k}=${v}`).sort().join('&'))
    await hold
    return Response.json(slice(url.searchParams))
  })
})
afterEach(() => vi.restoreAllMocks())

const history = (client: QueryClient) => client.getQueryData<History>(historyKey('t'))!
async function open() {
  const client = new QueryClient()
  await client.fetchQuery(historyQuery('t'))
  requests.length = 0
  return client
}

it('five cached pages survive one append', async () => {
  const client = await open()
  for (let i = 0; i < 4; i++) await loadWindow(client, 't', { before: history(client).items[0].ordinal })
  expect(history(client).items).toHaveLength(1000)
  const before = [...history(client).items]
  requests.length = 0
  rows.push(entry(1001))
  await syncHead(client, 't', 1001)
  expect(requests).toEqual(['after=1000&limit=200'])
  const now = history(client)
  expect(now.items).toHaveLength(1001)
  expect(before.every((row, index) => now.items[index] === row)).toBe(true)
  expect(new Set(now.items.map(row => row.id)).size).toBe(1001)
  expect(now.through).toBe(1001)
})

it('reads 201 new rows in two calls and skips a covered hint', async () => {
  const client = await open()
  for (let i = 1001; i <= 1201; i++) rows.push(entry(i))
  await syncHead(client, 't', 1201)
  expect(requests).toEqual(['after=1000&limit=200', 'after=1200&limit=200'])
  requests.length = 0
  await syncHead(client, 't', 1201)
  expect(requests).toEqual([])
})

it('coalesces hints and keeps one flight per cursor', async () => {
  const client = await open()
  rows.push(entry(1001), entry(1002))
  await Promise.all([syncHead(client, 't', 1001), syncHead(client, 't', 1002)])
  expect(requests).toEqual(['after=1000&limit=200'])
  expect(history(client).rangeEnd).toBe(1002)
  requests.length = 0
  await Promise.all([loadWindow(client, 't', { before: 801 }), loadWindow(client, 't', { before: 801 })])
  expect(requests).toEqual(['before=801&limit=200'])
  expect(history(client).items).toHaveLength(402)
})

it('an unknown target checks the head even when nothing is new, leaving the range unchanged', async () => {
  const client = await open()
  const before = history(client).items
  await syncHead(client, 't')
  expect(requests).toEqual(['after=1000&limit=200'])
  expect(history(client).items).toBe(before)
  expect(history(client).completedReadGeneration).toBeGreaterThan(1)
})

it('an old link replaces the range and appends raise only the known head', async () => {
  const client = await open()
  await loadWindow(client, 't', { around: 100 })
  expect(history(client).hasNewer).toBe(true)
  const end = history(client).rangeEnd
  rows.push(entry(1001))
  await syncHead(client, 't', 1001)
  expect(history(client).rangeEnd).toBe(end)
  expect(history(client).knownHead).toBe(1001)
  await loadWindow(client, 't', {})
  expect(history(client).hasNewer).toBe(false)
  expect(history(client).rangeEnd).toBe(1001)
})

it('an old result is dropped after the range was replaced', async () => {
  const client = await open()
  let release!: () => void
  hold = new Promise(resolve => { release = resolve })
  const older = loadWindow(client, 't', { before: 801 })
  await vi.waitFor(() => expect(requests).toHaveLength(1))
  hold = null
  await loadWindow(client, 't', { around: 100 })
  release()
  await older
  expect(history(client).items[0].ordinal).toBeLessThan(101)
  expect(history(client).hasNewer).toBe(true)
})

it('a targeted read wins over a page requested before it', async () => {
  const client = await open()
  rows[999] = entry(1000, { body: 'old' })
  await client.fetchQuery({ ...historyQuery('t'), staleTime: 0 })
  rows[999] = entry(1000, { body: 'new' })
  await refreshProjected(client, 't', ['e1000'])
  expect(history(client).items.at(-1)?.body).toBe('new')
  const revision = history(client).revision
  await refreshProjected(client, 't', ['e1000'])
  expect(history(client).revision).toBe(revision)
})

it('a duplicate ordinal with another id forces a resync from the newest page', async () => {
  const client = await open()
  client.setQueryData<History>(historyKey('t'), { ...history(client), rangeEnd: 999, through: 999 })
  rows[999] = entry(1000, { id: 'different' })
  await syncHead(client, 't', 1000)
  expect(history(client).items.at(-1)?.id).toBe('different')
  expect(history(client).rangeEnd).toBe(1000)
})

it('keeps history when a head read fails', async () => {
  const client = await open()
  rows.push(entry(1001))
  vi.mocked(globalThis.fetch).mockResolvedValueOnce(Response.json({ code: 'INTERNAL', message: 'x' }, { status: 500 }))
  await expect(syncHead(client, 't', 1001)).rejects.toBeDefined()
  expect(history(client).items).toHaveLength(200)
})

it('fails once, not in a loop, when Core says more exist but returns none', async () => {
  const client = await open()
  vi.mocked(globalThis.fetch).mockImplementation(async () => {
    requests.push('stuck')
    return Response.json({ items: [], has_older: false, has_newer: true, head_ordinal: 1001 })
  })
  await expect(syncHead(client, 't', 1001)).rejects.toThrow()
  expect(requests).toEqual(['stuck'])
})

it('keeps the legacy entries key apart from history', () => {
  expect(historyKey('t')).toEqual(['threads', 't', 'history-v1'])
})

it('the last reader to leave drops the reads in the air and a middle one does not', async () => {
  const client = await open()
  const first = holdHistory(client, 't')
  const second = holdHistory(client, 't')
  let release!: () => void
  hold = new Promise(resolve => { release = resolve })
  const older = loadWindow(client, 't', { before: 801 })
  await vi.waitFor(() => expect(requests).toHaveLength(1))
  first()
  release()
  await older
  expect(history(client).items).toHaveLength(400)
  hold = new Promise(resolve => { release = resolve })
  const again = loadWindow(client, 't', { before: 601 })
  await vi.waitFor(() => expect(requests).toHaveLength(2))
  second()
  release()
  await again
  // The answer was dropped: the range is still what it was before the read.
  expect(history(client).items).toHaveLength(400)
  expect(client.isFetching({ queryKey: ['threads', 't', 'entry-window'] })).toBe(0)
  // A new reader finds the thread usable.
  const third = holdHistory(client, 't')
  await loadWindow(client, 't', { before: 601 })
  expect(history(client).items).toHaveLength(600)
  third()
})

it('keeps counting head reads across a release, so an old read never counts for a later end', async () => {
  const client = await open()
  const before = headReadGeneration(client, 't')
  holdHistory(client, 't')()
  expect(headReadGeneration(client, 't')).toBe(before)
  rows.push(entry(1001))
  await syncHead(client, 't')
  expect(headReadGeneration(client, 't')).toBe(before + 1)
  expect(history(client).completedReadGeneration).toBe(before + 1)
})

it('syncs only a thread whose history is loaded, and keeps a failure for the reader', async () => {
  const bare = new QueryClient()
  await syncLoadedHead(bare, 't', 5)
  expect(requests).toEqual([])
  const client = await open()
  rows.push(entry(1001))
  vi.mocked(globalThis.fetch).mockResolvedValueOnce(Response.json({ code: 'INTERNAL', message: 'x' }, { status: 500 }))
  await syncLoadedHead(client, 't', 1001)
  expect(history(client).syncError).not.toBeNull()
  expect(history(client).items).toHaveLength(200)
  await syncLoadedHead(client, 't', 1001)
  expect(history(client).syncError).toBeNull()
  expect(history(client).rangeEnd).toBe(1001)
})
