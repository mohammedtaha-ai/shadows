// One job: an on/off choice this browser remembers.

import { useSyncExternalStore } from 'react'

export interface StoredFlag {
  /** The choice as it stands, in every component that shows it. */
  useValue: () => boolean
  set: (next: boolean) => void
}

/** Without storage the choice lasts as long as the page. */
export function storedFlag(key: string, initial: boolean): StoredFlag {
  const listeners = new Set<() => void>()
  let value: boolean | undefined
  const read = () => {
    if (value === undefined) {
      try {
        const saved = window.localStorage.getItem(key)
        value = saved === null ? initial : saved === 'on'
      } catch {
        value = initial
      }
    }
    return value
  }
  const subscribe = (listener: () => void) => {
    listeners.add(listener)
    return () => { listeners.delete(listener) }
  }
  return {
    useValue: () => useSyncExternalStore(subscribe, read),
    set: (next) => {
      value = next
      try {
        window.localStorage.setItem(key, next ? 'on' : 'off')
      } catch {
        // The page keeps it.
      }
      listeners.forEach((listener) => listener())
    },
  }
}
