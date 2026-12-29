// One job: the conversations this person pinned or put away, kept in this browser.
import { useSyncExternalStore } from 'react'

type Mark = 'pinned' | 'archived'
type Marks = Readonly<Record<Mark, readonly string[]>>
const KEY = 'shadows.threads.marks'
const NONE: Marks = { pinned: [], archived: [] }
const listeners = new Set<() => void>()

function read(): Marks {
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? 'null') as Partial<Record<Mark, unknown>> | null
    const ids = (value: unknown) => Array.isArray(value) ? value.filter(id => typeof id === 'string') : []
    return saved === null ? NONE : { pinned: ids(saved.pinned), archived: ids(saved.archived) }
  } catch { return NONE }
}
let held: Marks | null = null
const current = () => held ??= read()

/** A conversation carries one mark at most: pinning takes it back out of the archive. */
export function markThread(id: string, mark: Mark | null): void {
  const without = (ids: readonly string[]) => ids.filter(entry => entry !== id)
  const next: Marks = { pinned: without(current().pinned), archived: without(current().archived) }
  held = mark === null ? next : { ...next, [mark]: [...next[mark], id] }
  try { localStorage.setItem(KEY, JSON.stringify(held)) } catch { /* Lasts until the reload. */ }
  for (const listener of listeners) listener()
}

function subscribe(listener: () => void) {
  const reread = (event: StorageEvent) => { if (event.key === KEY) { held = null; listener() } }
  listeners.add(listener)
  window.addEventListener('storage', reread)
  return () => { listeners.delete(listener); window.removeEventListener('storage', reread) }
}

export function useThreadMarks(): Marks {
  return useSyncExternalStore(subscribe, current, () => NONE)
}
