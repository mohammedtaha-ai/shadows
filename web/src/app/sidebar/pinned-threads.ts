// One job: which conversations this browser keeps pinned, in the order they were pinned.
//
// Core has no pin: it is a reading preference of this browser, as the open
// projects are, and nothing on the daemon changes with it.

import { useSyncExternalStore } from 'react'

const KEY = 'shadows.sidebar.pinned'

/** `profile` names the AYLUL agent whose list the conversation is read from. */
export interface PinnedThread {
  project: string
  thread: string
  profile?: string
}

const NONE: readonly PinnedThread[] = []
const listeners = new Set<() => void>()
// Without storage the pins last until the reload.
let memory: readonly PinnedThread[] = NONE
let seen: { raw: string | null; pins: readonly PinnedThread[] } = { raw: null, pins: NONE }

function isPin(value: unknown): value is PinnedThread {
  if (typeof value !== 'object' || value === null) return false
  const { project, thread, profile } = value as Record<string, unknown>
  return typeof project === 'string' && typeof thread === 'string' && (profile === undefined || typeof profile === 'string')
}

/** The same array until the stored text changes, as `useSyncExternalStore` needs. */
function read(): readonly PinnedThread[] {
  let raw: string | null
  try {
    raw = window.localStorage.getItem(KEY)
  } catch {
    return memory
  }
  if (raw === seen.raw) return seen.pins
  let pins = NONE
  try {
    const value: unknown = raw === null ? null : JSON.parse(raw)
    if (Array.isArray(value)) pins = value.filter(isPin)
  } catch {
    // Anything but a list of pins reads as none.
  }
  seen = { raw, pins }
  return pins
}

function write(pins: readonly PinnedThread[]): void {
  memory = pins
  try {
    window.localStorage.setItem(KEY, JSON.stringify(pins))
  } catch {
    // Storage is a convenience; `memory` holds the pins.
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

export function usePinnedThreads() {
  const pins = useSyncExternalStore(subscribe, read, () => NONE)
  return {
    pins,
    isPinned: (thread: string) => pins.some((pin) => pin.thread === thread),
    /** Reads the store again, so a pin made in another tab is kept. */
    togglePin: (pin: PinnedThread) => {
      const now = read()
      write(now.some((other) => other.thread === pin.thread)
        ? now.filter((other) => other.thread !== pin.thread)
        : [...now, pin])
    },
  }
}
