// One job: which conversations this browser keeps put away.
//
// Core has no archive for a conversation: it is a reading preference of this browser, as the pins are.
// The same key also holds `pinned`, conversation ids that another build of this app pinned without
// saying whose they are. Every write here keeps them, until pinned-threads finds the list each is in.

import { useSyncExternalStore } from 'react'

interface Marks {
  readonly archived: readonly string[]
  /** Pinned, with no project or agent named. */
  readonly pinned: readonly string[]
}

const KEY = 'shadows.threads.marks'
const NONE: Marks = { archived: [], pinned: [] }
const listeners = new Set<() => void>()
// Without storage the marks last until the reload.
let memory: Marks = NONE
let seen: { raw: string | null; marks: Marks } = { raw: null, marks: NONE }

const ids = (value: unknown) => Array.isArray(value) ? value.filter(id => typeof id === 'string') : []

/** The same object until the stored text changes, as `useSyncExternalStore` needs. */
function read(): Marks {
  let raw: string | null
  try {
    raw = window.localStorage.getItem(KEY)
  } catch {
    return memory
  }
  if (raw === seen.raw) return seen.marks
  let marks = NONE
  try {
    const saved = JSON.parse(raw ?? 'null') as { archived?: unknown; pinned?: unknown } | null
    if (saved !== null) marks = { archived: ids(saved.archived), pinned: ids(saved.pinned) }
  } catch {
    // Anything but marks reads as none.
  }
  seen = { raw, marks }
  return marks
}

function write(marks: Marks): void {
  memory = marks
  try {
    window.localStorage.setItem(KEY, JSON.stringify(marks))
  } catch {
    // Storage is a convenience; `memory` holds the marks.
  }
  for (const listener of listeners) listener()
}

function subscribe(listener: () => void) {
  listeners.add(listener)
  window.addEventListener('storage', listener)
  return () => {
    listeners.delete(listener)
    window.removeEventListener('storage', listener)
  }
}

const without = (from: readonly string[], gone: readonly string[]) => from.filter(id => !gone.includes(id))

/** The pins still waiting for the list that holds them, and what is put away, which is never pinned. */
export const unplacedPins = (): Marks => read()

/** These are placed, or no longer wanted, so nothing brings them back. */
export function forgetUnplacedPins(threads: readonly string[]): void {
  const now = read()
  if (now.pinned.some(id => threads.includes(id))) write({ ...now, pinned: without(now.pinned, threads) })
}

/** Each change reads the store again, so a mark made in another tab is kept. */
export function useArchivedThreads() {
  const { archived } = useSyncExternalStore(subscribe, read, () => NONE)
  return {
    isArchived: (thread: string) => archived.includes(thread),
    archive: (thread: string) => {
      const now = read()
      write({ archived: [...without(now.archived, [thread]), thread], pinned: without(now.pinned, [thread]) })
    },
    restore: (thread: string) => {
      const now = read()
      if (now.archived.includes(thread)) write({ ...now, archived: without(now.archived, [thread]) })
    },
  }
}
