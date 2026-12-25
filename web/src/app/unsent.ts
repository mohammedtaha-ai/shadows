// One job: what a person wrote and has not sent, kept for each conversation on this computer, so
// opening another conversation or starting the app again loses none of it.
import { useCallback, useState, useSyncExternalStore } from 'react'

const PREFIX = 'shadows.unsent.'
const listeners = new Set<() => void>()
/** Stands in where the browser gives no storage: kept until the page closes. */
const page = new Map<string, string>()

/** A conversation's own place. */
export const inThread = (threadId: string) => `thread.${threadId}`
export const inGroup = (groupId: string) => `group.${groupId}`

function read(key: string): string {
  try { return localStorage.getItem(PREFIX + key) ?? '' } catch { return page.get(key) ?? '' }
}

function write(key: string, value: string) {
  try {
    if (value === '') localStorage.removeItem(PREFIX + key)
    else localStorage.setItem(PREFIX + key, value)
  } catch { page.set(key, value) }
  listeners.forEach(listener => listener())
}

function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => { listeners.delete(listener) }
}

/** The conversation is gone, or its message went on without this box. */
export function forgetUnsent(place: string) {
  write(`${place}.text`, '')
  write(`${place}.quotes`, '')
}

/** One part of a place's unsent message. Setting it works after the page moved on, so a message
 * that is taken late does not come back as unsent. `initial` replaces what was kept. */
export function useUnsent(place: string, part: 'text' | 'quotes', initial?: string) {
  const key = `${place}.${part}`
  useState(() => { if (initial !== undefined) write(key, initial) })
  const value = useSyncExternalStore(subscribe, () => read(key))
  const set = useCallback((next: string | ((now: string) => string)) => {
    write(key, typeof next === 'function' ? next(read(key)) : next)
  }, [key])
  return [value, set] as const
}
