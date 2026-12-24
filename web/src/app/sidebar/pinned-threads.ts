// One job: which conversations this browser keeps pinned, in the order they were pinned.
//
// Core has no pin: it is a reading preference of this browser, as the open
// projects are, and nothing on the daemon changes with it.

import { useLayoutEffect, useSyncExternalStore } from 'react'
import type { PlanningThread } from '@/api/threads'
import { forgetUnplacedPins, unplacedPins } from './archived-threads'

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

/** Whether the pins outlive a reload. */
function write(pins: readonly PinnedThread[]): boolean {
  memory = pins
  let kept = true
  try {
    window.localStorage.setItem(KEY, JSON.stringify(pins))
  } catch {
    // Storage is a convenience; `memory` holds the pins.
    kept = false
  }
  for (const listener of listeners) listener()
  return kept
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
      forgetUnplacedPins([pin.thread])
      const now = read()
      write(now.some((other) => other.thread === pin.thread)
        ? now.filter((other) => other.thread !== pin.thread)
        : [...now, pin])
    },
  }
}

/** Pins kept by conversation alone say nothing of whose they are, so each is placed the first time the
    list that holds it is read; the others wait. Placed once, it is an ordinary pin and is not brought back. */
export function usePlacedPins(project: string, profile: string | undefined, threads: readonly PlanningThread[] | undefined) {
  useLayoutEffect(() => {
    if (threads === undefined) return
    const { pinned, archived } = unplacedPins()
    const listed = new Set(threads.map(thread => thread.id))
    // A design conversation shows under its parent, so its own mark stays where it is.
    const own = new Set(threads.filter(thread => !thread.design_parent_thread_id || !listed.has(thread.design_parent_thread_id))
      .map(thread => thread.id))
    const found = pinned.filter(id => own.has(id))
    if (found.length === 0) return
    const now = read()
    const added = found.filter(id => !archived.includes(id) && !now.some(pin => pin.thread === id))
      .map(thread => ({ project, thread, ...(profile === undefined ? {} : { profile }) }))
    // Forgotten only once the new pins are kept, so a full storage loses none.
    if (added.length === 0 || write([...now, ...added])) forgetUnplacedPins(found)
  }, [project, profile, threads])
}
