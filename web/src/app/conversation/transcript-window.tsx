/* eslint-disable react/only-export-components -- The reader's choices are read by the rows the window draws; their hooks stay beside the window that provides them. */
// One job: drawing the transcript's items inside one scroller, mounting only those near the
// viewport once it can be measured, and keeping the reader's choices (an open box, an open
// detail) for the thread whether or not their row is mounted.

import { motion } from 'motion/react'
import { createContext, type ReactNode, useCallback, useContext, useEffect, useLayoutEffect, useMemo, useState, useSyncExternalStore } from 'react'
import type { EntryHistoryView } from './use-entry-history'
import { useMessageFollow } from './use-message-follow'
import type { TranscriptItem } from './transcript-items'

/** What the reader chose in a thread's transcript, by row key: boxes and groups opened or folded,
 * and tool details shown. Outlives the rows it describes. */
export interface TranscriptState {
  subscribe: (listener: () => void) => () => void
  version: () => number
  choice: (keys: readonly string[]) => boolean | undefined
  choose: (keys: readonly string[], open: boolean) => void
  shown: (key: string) => boolean
  show: (key: string, on: boolean) => void
}

function createState(): TranscriptState {
  const chosen = new Map<string, boolean>()
  const details = new Set<string>()
  const listeners = new Set<() => void>()
  let version = 0
  const changed = () => { version += 1; listeners.forEach((listener) => listener()) }
  return {
    subscribe: (listener) => { listeners.add(listener); return () => { listeners.delete(listener) } },
    version: () => version,
    choice: (keys) => keys.map((key) => chosen.get(key)).find((value) => value !== undefined),
    choose: (keys, open) => {
      if (keys.every((key) => chosen.get(key) === open)) return
      keys.forEach((key) => chosen.set(key, open))
      changed()
    },
    shown: (key) => details.has(key),
    show: (key, on) => {
      if (details.has(key) === on) return
      if (on) details.add(key)
      else details.delete(key)
      changed()
    },
  }
}

const NO_STATE: TranscriptState = {
  subscribe: () => () => {},
  version: () => 0,
  choice: () => undefined,
  choose: () => {},
  shown: () => false,
  show: () => {},
}

/** The keys a thread's transcript has drawn, by its state. */
const drawn = new WeakMap<TranscriptState, Set<string>>()
function seenKeys(state: TranscriptState): Set<string> {
  let keys = drawn.get(state)
  if (keys === undefined) drawn.set(state, keys = new Set())
  return keys
}

const StateContext = createContext<TranscriptState | null>(null)

/** A box's or group's open state: the reader's choice, else `fallback`. Kept in the thread's
 * transcript state when there is one, in the component otherwise. `keys` name the rows it covers,
 * so the choice survives the first row moving. */
export function useOpenChoice(keys: readonly string[], fallback: boolean): [boolean, (open: boolean) => void] {
  const store = useContext(StateContext)
  const [local, setLocal] = useState<boolean | null>(null)
  const held = store ?? NO_STATE
  useSyncExternalStore(held.subscribe, held.version)
  const choice = store === null ? local ?? undefined : store.choice(keys)
  const choose = useCallback((open: boolean) => {
    if (store === null) setLocal(open)
    else store.choose(keys, open)
  // The keys are values: a new array of the same names is the same choice.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [store, keys.join('\n')])
  return [choice ?? fallback, choose]
}

/** Whether one tool's detail is open, kept the same way. */
export function useDetailShown(key: string): [boolean, (on: boolean) => void] {
  const store = useContext(StateContext)
  const [local, setLocal] = useState(false)
  const held = store ?? NO_STATE
  useSyncExternalStore(held.subscribe, held.version)
  const set = useCallback((on: boolean) => {
    if (store === null) setLocal(on)
    else store.show(key, on)
  }, [store, key])
  return [store === null ? local : store.shown(key), set]
}

/** The thread's transcript state, new for each thread. */
export function useTranscriptState(threadId: string): TranscriptState {
  // eslint-disable-next-line react-hooks/exhaustive-deps
  return useMemo(createState, [threadId])
}

export function TranscriptWindow({
  items,
  renderItem,
  history,
  threadId,
  state,
  overlay,
  unavailable,
  quiet,
}: {
  items: readonly TranscriptItem[]
  renderItem: (item: TranscriptItem) => ReactNode
  /** Paging, when the transcript is a thread's; absent for a transcript given whole. */
  history: EntryHistoryView | undefined
  threadId: string
  state: TranscriptState
  /** Drawn over the scroller's lower edge, outside the list. */
  overlay?: (follow: { detached: boolean; jump: () => void }) => ReactNode
  /** Says an old link's message is not in the thread, once. */
  unavailable?: (missing: boolean) => void
  /** Rows that appear without fading in. */
  quiet?: (item: TranscriptItem) => boolean
}) {
  const follow = useMessageFollow(threadId, history, items, state)
  const { scroller, virtualizer, measurable } = follow
  useEffect(() => { unavailable?.(follow.missing) }, [follow.missing, unavailable])

  // A row that arrives once the thread is on screen fades in; one that is only mounted again
  // by scrolling does not.
  const seen = seenKeys(state)
  const arrived = seen.size > 0
  useLayoutEffect(() => {
    for (const item of items) seenKeys(state).add(item.key)
  }, [items, state])

  const virtual = measurable ? virtualizer.getVirtualItems() : null
  const drawn = virtual === null
    ? items.map((item, index) => ({ item, index, start: 0 }))
    : virtual.flatMap((row) => { const item = items[row.index]; return item === undefined ? [] : [{ item, index: row.index, start: row.start }] })

  return (
    <StateContext value={state}>
    <div className="relative flex min-h-0 flex-1 flex-col">
      <div ref={scroller} onScroll={follow.onScroll} className="min-h-0 flex-1 overflow-y-auto">
        <ol
          className={virtual === null ? 'relative mx-auto max-w-4xl py-8' : 'relative mx-auto max-w-4xl'}
          style={virtual === null ? undefined : { height: virtualizer.getTotalSize() }}
        >
          {drawn.map(({ item, index, start }) => (
            <li
              key={item.key}
              data-index={index}
              data-item={item.type}
              ref={virtual === null ? undefined : virtualizer.measureElement}
              style={virtual === null ? undefined : { position: 'absolute', top: 0, left: 0, width: '100%', transform: `translateY(${start}px)` }}
              className={joined(item) ? 'px-6 pb-0' : 'px-6 pb-6 last:pb-0'}
            >
              <motion.div
                initial={arrived && !seen.has(item.key) && quiet?.(item) !== true ? { opacity: 0, y: 6 } : false}
                animate={{ opacity: 1, y: 0 }}
                transition={{ duration: 0.18, ease: 'easeOut' }}
              >
                {renderItem(item)}
              </motion.div>
            </li>
          ))}
        </ol>
      </div>
      {overlay?.({ detached: follow.detached, jump: follow.jump })}
    </div>
    </StateContext>
  )
}

/** A row that continues the frame of the one after it has no gap below. */
function joined(item: TranscriptItem): boolean {
  return item.type === 'turn-head' || (item.type === 'turn-member' && !item.last)
}
