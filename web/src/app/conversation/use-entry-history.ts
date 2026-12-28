// One job: a thread's transcript as the screen reads it — the cached range, and the actions
// that move that range (older, newer, an old link, back to the head).

import { tr } from '@/i18n'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useCallback, useEffect, useRef, useState } from 'react'
import { historyQuery, holdHistory, loadWindow, syncLoadedHead, type ThreadEntry } from '@/api/threads'

export interface EntryHistoryView {
  /** The loaded range, ascending; undefined until the first read answers. */
  data: readonly ThreadEntry[] | undefined
  isPending: boolean
  isFetching: boolean
  isError: boolean
  error: Error | null
  /** Reads the newest page again after a failed first read, else checks the head. */
  refetch: () => Promise<void>
  knownHead: number | null
  headReadStartedAt: number
  /** The newest head read that completed; compared with `headReadGeneration` at a turn's end. */
  completedReadGeneration: number
  hasOlder: boolean
  /** An old link's window is shown and the head lies beyond it. */
  hasNewer: boolean
  loadingOlder: boolean
  loadOlder: () => Promise<void>
  loadNewer: () => Promise<void>
  seek: (ordinal: number) => Promise<void>
  returnToHead: () => Promise<void>
  /** Why the last move of the range failed, or why the head could not be read. */
  rangeError: Error | null
}

function asError(value: unknown): Error {
  return value instanceof Error ? value : new Error(tr('conversation.conversationUnread'))
}

/** The calling component's reading of one thread's transcript. Leaving it as the last reader
 * of the thread drops the reads still in the air. */
export function useEntryHistory(threadId: string): EntryHistoryView {
  const client = useQueryClient()
  const query = useQuery(historyQuery(threadId))
  useEffect(() => holdHistory(client, threadId), [client, threadId])

  const [loadingOlder, setLoadingOlder] = useState(false)
  const [moveError, setMoveError] = useState<Error | null>(null)
  const olderFrom = useRef<number | null>(null)
  const alive = useRef(true)
  useEffect(() => {
    alive.current = true
    return () => { alive.current = false }
  }, [])

  const history = query.data
  const first = history?.items[0]?.ordinal ?? null
  const end = history?.rangeEnd ?? null

  const run = useCallback(async (window: Parameters<typeof loadWindow>[2]) => {
    setMoveError(null)
    try {
      await loadWindow(client, threadId, window)
    } catch (error) {
      if (alive.current) setMoveError(asError(error))
    }
  }, [client, threadId])

  const loadOlder = useCallback(async () => {
    // One read per cursor: a second ask for the same range waits on nothing and does nothing.
    if (first === null || olderFrom.current === first || history?.hasOlder !== true) return
    olderFrom.current = first
    setLoadingOlder(true)
    try {
      await run({ before: first })
    } finally {
      olderFrom.current = null
      if (alive.current) setLoadingOlder(false)
    }
  }, [first, history?.hasOlder, run])

  const loadNewer = useCallback(async () => {
    if (end === null || history?.hasNewer !== true) return
    await run({ after: end })
  }, [end, history?.hasNewer, run])

  const seek = useCallback(async (ordinal: number) => {
    const items = history?.items
    if (items !== undefined && items.some(entry => entry.ordinal === ordinal)) return
    await run({ around: ordinal })
  }, [history?.items, run])

  const returnToHead = useCallback(() => run({}), [run])

  const refetch = useCallback(async () => {
    if (query.isError) { await query.refetch(); return }
    setMoveError(null)
    await syncLoadedHead(client, threadId)
  }, [client, query, threadId])

  return {
    data: history?.items,
    isPending: query.isPending,
    isFetching: query.isFetching,
    isError: query.isError,
    error: query.error,
    refetch,
    knownHead: history?.knownHead ?? null,
    headReadStartedAt: history?.headReadStartedAt ?? 0,
    completedReadGeneration: history?.completedReadGeneration ?? 0,
    hasOlder: history?.hasOlder ?? false,
    hasNewer: history?.hasNewer ?? false,
    loadingOlder,
    loadOlder,
    loadNewer,
    seek,
    returnToHead,
    rangeError: moveError ?? (history?.syncError == null ? null : new Error(history.syncError)),
  }
}
