// One job: the transcript cache. One contiguous ascending range of a thread's
// entries lives under one key; a window or head read merges into it against the
// current object, so an append transfers only what is new and a late answer
// cannot undo a newer one. Core owns what an entry is and which page follows:
// this file only joins pages the daemon answered.
//
// Nothing here imports threads.ts at runtime: threads.ts re-exports this file.
import { tr } from '@/i18n'
import { queryOptions, type QueryClient } from '@tanstack/react-query'
import { readEntryPage, readProjectedEntry, type EntryPage, type WindowRequest } from './entry-pages'
import type { ThreadEntry } from './threads'

export type History = {
  /** One contiguous ascending range, ending at the head unless an old link replaced it. */
  items: readonly ThreadEntry[]
  hasOlder: boolean
  /** True only while an old link's window is shown. */
  hasNewer: boolean
  /** Last ordinal inside `items`. */
  rangeEnd: number | null
  /** Highest ordinal Core has announced (a stream hint or a head read). */
  knownHead: number | null
  /** Last ordinal merged contiguously from the head; equals `rangeEnd` while the range is at the head. */
  through: number | null
  /** Start of the most recent successful head read. */
  headReadStartedAt: number
  /** Generation of the most recent successful head read; a read started after an event counts only above it. */
  completedReadGeneration: number
  /** Why the last head check failed, until a later check succeeds; the range stays as it was. */
  syncError: string | null
  revision: number
}

export const historyKey = (threadId: string) => ['threads', threadId, 'history-v1'] as const
const windowPrefix = (threadId: string) => ['threads', threadId, 'entry-window'] as const
const COALESCE_MS = 50
const PROJECTED_BATCH = 4
const PAGE = 200

type Pending = { target: number; force: boolean }
type Coordinator = {
  /** Bumps when the range is replaced, so an older answer is dropped. */
  epoch: number
  issue: number
  headGeneration: number
  inflight: number
  /** The issue number of the newest targeted read of each entry id. */
  stamps: Map<string, number>
  pending: Pending | null
  loop: Promise<void> | null
}

const coordinators = new WeakMap<QueryClient, Map<string, Coordinator>>()

function coordinatorOf(client: QueryClient, threadId: string): Coordinator {
  let byThread = coordinators.get(client)
  if (!byThread) coordinators.set(client, byThread = new Map())
  let found = byThread.get(threadId)
  if (!found) byThread.set(threadId, found = { epoch: 0, issue: 0, headGeneration: 0, inflight: 0,
    stamps: new Map(), pending: null, loop: null })
  return found
}

async function tracked<T>(coord: Coordinator, work: () => Promise<T>): Promise<T> {
  coord.inflight++
  try {
    return await work()
  } finally {
    coord.inflight--
    if (coord.inflight === 0) coord.stamps.clear()
  }
}

function selector(window: WindowRequest): string {
  return Object.entries({ limit: PAGE, ...window }).sort(([a], [b]) => a.localeCompare(b))
    .map(([name, value]) => `${name}=${value}`).join('&')
}

const same = (a: ThreadEntry, b: ThreadEntry) => a === b || JSON.stringify(a) === JSON.stringify(b)

function highest(...values: (number | null | undefined)[]): number | null {
  const present = values.filter((value): value is number => typeof value === 'number')
  return present.length ? Math.max(...present) : null
}

function fromPage(cur: History | undefined, page: EntryPage, headRead: { startedAt: number; generation: number } | null): History {
  const known = new Map((cur?.items ?? []).map(entry => [entry.id, entry]))
  const items = page.items.map(entry => {
    const old = known.get(entry.id)
    return old && same(old, entry) ? old : entry
  })
  const rangeEnd = items.at(-1)?.ordinal ?? null
  return {
    items,
    hasOlder: page.has_older,
    hasNewer: page.has_newer,
    rangeEnd,
    knownHead: highest(cur?.knownHead, page.head_ordinal, rangeEnd),
    through: page.has_newer ? cur?.through ?? null : rangeEnd,
    headReadStartedAt: headRead?.startedAt ?? cur?.headReadStartedAt ?? 0,
    completedReadGeneration: Math.max(headRead?.generation ?? 0, cur?.completedReadGeneration ?? 0),
    syncError: null,
    revision: (cur?.revision ?? -1) + 1,
  }
}

/** Joins a page onto one end of the range. Rows already held are reconciled by id and a
 * row older than a later targeted read keeps the targeted version. A row that disagrees
 * with a held ordinal, repeats an id elsewhere or lands on the wrong side is a conflict. */
function mergePage(existing: readonly ThreadEntry[], incoming: readonly ThreadEntry[], side: 'before' | 'after',
  bound: number, issue: number, stamps: ReadonlyMap<string, number>): readonly ThreadEntry[] | 'conflict' {
  const byOrdinal = new Map(existing.map(entry => [entry.ordinal, entry]))
  const ids = new Set(existing.map(entry => entry.id))
  const replaced = new Map<number, ThreadEntry>()
  const added: ThreadEntry[] = []
  let previous = -1
  for (const entry of incoming) {
    if (entry.ordinal <= previous) return 'conflict'
    previous = entry.ordinal
    const held = byOrdinal.get(entry.ordinal)
    if (held) {
      if (held.id !== entry.id) return 'conflict'
      if ((stamps.get(entry.id) ?? -1) > issue || same(held, entry)) continue
      replaced.set(entry.ordinal, entry)
    } else {
      if (ids.has(entry.id)) return 'conflict'
      if (side === 'after' ? entry.ordinal <= bound : entry.ordinal >= bound) return 'conflict'
      added.push(entry)
    }
  }
  if (!replaced.size && !added.length) return existing
  const base = replaced.size ? existing.map(entry => replaced.get(entry.ordinal) ?? entry) : existing
  return side === 'after' ? [...base, ...added] : [...added, ...base]
}

function cancelWindows(client: QueryClient, threadId: string) {
  return client.cancelQueries({ queryKey: windowPrefix(threadId) })
}

function readWindow(client: QueryClient, threadId: string, window: WindowRequest) {
  return client.fetchQuery({
    queryKey: [...windowPrefix(threadId), selector(window)],
    queryFn: ({ signal }) => readEntryPage(threadId, window, signal),
    gcTime: 0,
    staleTime: 0,
  })
}

/** The newest 200 entries, read once. Later changes merge into this cache. */
export function historyQuery(threadId: string) {
  return queryOptions({
    queryKey: historyKey(threadId),
    queryFn: async ({ client, signal }): Promise<History> => {
      const coord = coordinatorOf(client, threadId)
      return tracked(coord, async () => {
        coord.epoch++
        const generation = ++coord.headGeneration
        const startedAt = Date.now()
        await cancelWindows(client, threadId)
        const page = await readEntryPage(threadId, { limit: PAGE }, signal)
        return fromPage(client.getQueryData<History>(historyKey(threadId)), page, { startedAt, generation })
      })
    },
    staleTime: Infinity,
    refetchOnWindowFocus: false,
    gcTime: 5 * 60_000,
  })
}

/** Reads one window and merges it. Resolves to the page applied, or undefined when the
 * answer was dropped because the range moved on. */
async function applyWindow(client: QueryClient, threadId: string, window: WindowRequest): Promise<EntryPage | undefined> {
  const coord = coordinatorOf(client, threadId)
  const key = historyKey(threadId)
  const replace = window.around !== undefined || (window.before === undefined && window.after === undefined)
  return tracked(coord, async () => {
    const issue = ++coord.issue
    const headRead = replace && window.around === undefined
      ? { startedAt: Date.now(), generation: ++coord.headGeneration } : null
    let epoch = coord.epoch
    if (replace) {
      epoch = ++coord.epoch
      await cancelWindows(client, threadId)
    }
    let page: EntryPage
    try {
      page = await readWindow(client, threadId, window)
    } catch (error) {
      if (coord.epoch !== epoch) return undefined
      throw error
    }
    if (coord.epoch !== epoch) return undefined
    if (replace) {
      client.setQueryData<History>(key, cur => fromPage(cur, page, headRead))
      return page
    }
    let applied = false
    let conflict = false
    client.setQueryData<History>(key, cur => {
      if (!cur) return cur
      const side = window.before !== undefined ? 'before' : 'after'
      const bound = side === 'before' ? cur.items[0]?.ordinal : cur.rangeEnd
      if (bound == null || bound !== (side === 'before' ? window.before : window.after)) return cur
      const merged = mergePage(cur.items, page.items, side, bound, issue, coord.stamps)
      if (merged === 'conflict') { conflict = true; return cur }
      applied = true
      const rangeEnd = merged.at(-1)?.ordinal ?? null
      const knownHead = highest(cur.knownHead, page.head_ordinal, rangeEnd)
      const hasOlder = side === 'before' ? page.has_older : cur.hasOlder
      const hasNewer = side === 'after' && cur.hasNewer ? page.has_newer : cur.hasNewer
      const through = hasNewer ? cur.through : side === 'after' ? rangeEnd : cur.through
      if (merged === cur.items && hasOlder === cur.hasOlder && hasNewer === cur.hasNewer
        && knownHead === cur.knownHead && through === cur.through) return cur
      return { ...cur, items: merged, hasOlder, hasNewer, rangeEnd, knownHead, through, revision: cur.revision + 1 }
    })
    if (conflict) {
      // The range and Core disagree about an ordinal: start again from the newest page.
      await applyWindow(client, threadId, { limit: PAGE })
      return undefined
    }
    return applied ? page : undefined
  })
}

/** Reads one window: `before` and `after` join the range, `around` and a bare limit replace it. */
export async function loadWindow(client: QueryClient, threadId: string, window: WindowRequest): Promise<void> {
  await applyWindow(client, threadId, window)
}

function raiseKnownHead(client: QueryClient, threadId: string, head: number | null | undefined) {
  if (typeof head !== 'number') return
  client.setQueryData<History>(historyKey(threadId), cur =>
    cur && (cur.knownHead ?? -1) < head ? { ...cur, knownHead: head } : cur)
}

async function syncOnce(client: QueryClient, threadId: string, coord: Coordinator, target: number, force: boolean) {
  const key = historyKey(threadId)
  if (!client.getQueryData<History>(key)) await client.fetchQuery(historyQuery(threadId))
  let cur = client.getQueryData<History>(key)
  if (!cur) return
  if (target >= 0) raiseKnownHead(client, threadId, target)
  if (cur.hasNewer) {
    // An old link's window is shown: only the announced head moves; Latest reads from the range's end.
    if (force) raiseKnownHead(client, threadId, (await readEntryPage(threadId, { limit: 1 }, new AbortController().signal)).head_ordinal)
    return
  }
  if (!force && target >= 0 && cur.through !== null && cur.through >= target) return
  if (cur.through === null) {
    await applyWindow(client, threadId, { limit: PAGE })
    return
  }
  const generation = ++coord.headGeneration
  const startedAt = Date.now()
  const epoch = coord.epoch
  for (;;) {
    cur = client.getQueryData<History>(key)
    if (!cur || cur.hasNewer || cur.rangeEnd === null || coord.epoch !== epoch) return
    const from = cur.rangeEnd
    const page = await applyWindow(client, threadId, { after: from })
    const now = client.getQueryData<History>(key)
    if (!page || !now || coord.epoch !== epoch) return
    if (now.rangeEnd === from) {
      if (page.has_newer) throw new Error(tr('common.conversationUnreadPast'))
      break
    }
    if (!page.has_newer) break
    if (!force && target >= 0 && now.through !== null && now.through >= target) break
  }
  client.setQueryData<History>(key, now => now && coord.epoch === epoch
    ? { ...now, headReadStartedAt: startedAt, completedReadGeneration: Math.max(now.completedReadGeneration, generation),
      revision: now.revision + 1 } : now)
}

function recordSyncError(client: QueryClient, threadId: string, error: unknown) {
  const message = error instanceof Error ? error.message : tr('common.theConversationCouldNotBeRead')
  client.setQueryData<History>(historyKey(threadId), cur =>
    cur && cur.syncError !== message ? { ...cur, syncError: message, revision: cur.revision + 1 } : cur)
}

async function runLoop(client: QueryClient, threadId: string, coord: Coordinator) {
  try {
    await new Promise(resolve => setTimeout(resolve, COALESCE_MS))
    while (coord.pending) {
      const { target, force } = coord.pending
      coord.pending = null
      try {
        await syncOnce(client, threadId, coord, target, force)
      } catch (error) {
        recordSyncError(client, threadId, error)
        throw error
      }
      client.setQueryData<History>(historyKey(threadId), cur =>
        cur?.syncError ? { ...cur, syncError: null, revision: cur.revision + 1 } : cur)
    }
  } finally {
    coord.loop = null
    coord.pending = null
  }
}

/** Brings the range to Core's head. A hint within 50 ms of another is read together; a
 * hint already covered reads nothing; no target asks Core for its head even when nothing
 * new is expected. One sync runs per thread and drains hints that arrive while it reads. */
export function syncHead(client: QueryClient, threadId: string, target?: number): Promise<void> {
  const coord = coordinatorOf(client, threadId)
  const pending = coord.pending ??= { target: -1, force: false }
  if (target === undefined) pending.force = true
  else pending.target = Math.max(pending.target, target)
  return coord.loop ??= runLoop(client, threadId, coord)
}

/** Re-reads loaded entries by id, four at a time, so a card whose status Core changed
 * updates in place. An entry outside the range is ignored; a later read of an id wins over
 * a page that was requested before it. */
export async function refreshProjected(client: QueryClient, threadId: string, ids: readonly string[]): Promise<void> {
  const coord = coordinatorOf(client, threadId)
  const one = (id: string) => tracked(coord, async () => {
    const issue = ++coord.issue
    const epoch = coord.epoch
    let entry: ThreadEntry
    try {
      entry = await client.fetchQuery({
        queryKey: [...windowPrefix(threadId), 'entry', id],
        queryFn: ({ signal }) => readProjectedEntry(threadId, id, signal),
        gcTime: 0,
        staleTime: 0,
      })
    } catch (error) {
      if (coord.epoch !== epoch) return
      throw error
    }
    if (coord.epoch !== epoch) return
    coord.stamps.set(id, issue)
    client.setQueryData<History>(historyKey(threadId), cur => {
      const held = cur?.items.find(item => item.id === id)
      if (!cur || !held || held.ordinal !== entry.ordinal || same(held, entry)) return cur
      return { ...cur, items: cur.items.map(item => item === held ? entry : item), revision: cur.revision + 1 }
    })
  })
  for (let at = 0; at < ids.length; at += PROJECTED_BATCH)
    await Promise.all(ids.slice(at, at + PROJECTED_BATCH).map(one))
}

/** Like `syncHead`, for a thread whose history is loaded or loading; a thread nobody reads
 * is left alone. A failure is kept on the history for its retry control, never thrown. */
export async function syncLoadedHead(client: QueryClient, threadId: string, target?: number): Promise<void> {
  if (!client.getQueryCache().find({ queryKey: historyKey(threadId) })) return
  try {
    await syncHead(client, threadId, target)
  } catch {
    // recordSyncError has put it on the history.
  }
}

/** The number of the newest head read begun. A read counts for a moment only when it
 * completed with a higher number than the one current at that moment. */
export function headReadGeneration(client: QueryClient, threadId: string): number {
  return coordinatorOf(client, threadId).headGeneration
}

const holders = new WeakMap<QueryClient, Map<string, number>>()

/** Counts a reader of a thread's history. The last reader to leave drops the reads still in
 * the air: their answers would land on a transcript nobody shows. */
export function holdHistory(client: QueryClient, threadId: string): () => void {
  let byThread = holders.get(client)
  if (!byThread) holders.set(client, byThread = new Map())
  byThread.set(threadId, (byThread.get(threadId) ?? 0) + 1)
  let released = false
  return () => {
    if (released) return
    released = true
    const left = (byThread.get(threadId) ?? 1) - 1
    if (left > 0) { byThread.set(threadId, left); return }
    byThread.delete(threadId)
    const coord = coordinators.get(client)?.get(threadId)
    if (!coord) return
    // The number of head reads stays, so a later reader compares against it.
    coord.epoch++
    coord.pending = null
    coord.stamps.clear()
    void cancelWindows(client, threadId)
  }
}
