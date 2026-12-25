// One job: what the person chose to be told of outside the window, in this browser.
import { useSyncExternalStore } from 'react'
import type { NewsKind } from './news'

export interface NewsChoice extends Readonly<Record<NewsKind, boolean>> {
  readonly on: boolean
  /** Names what each thing is about, where otherwise only its project and kind are told. */
  readonly titles: boolean
  /** The browser said yes and then could not show one. */
  readonly broken: boolean
}

const KEY = 'shadows.news'
const FIRST: NewsChoice = { on: false, needs: true, stops: true, ready: true, titles: false, broken: false }

const listeners = new Set<() => void>()
let choice: NewsChoice | undefined

function read(): NewsChoice {
  if (choice === undefined) {
    choice = FIRST
    try {
      const saved: unknown = JSON.parse(window.localStorage.getItem(KEY) ?? '{}')
      const kept = Object.entries(saved ?? {}).filter(([name, value]) => name in FIRST && typeof value === 'boolean')
      choice = { ...FIRST, ...Object.fromEntries(kept) }
    } catch {
      // Nothing readable was kept.
    }
  }
  return choice
}

function tell() {
  for (const listener of listeners) listener()
}

/** Another tab's change holds here too. */
function onStorage(event: StorageEvent) {
  if (event.key !== KEY && event.key !== null) return
  choice = undefined
  tell()
}

function subscribe(listener: () => void) {
  if (listeners.size === 0) window.addEventListener('storage', onStorage)
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
    if (listeners.size === 0) window.removeEventListener('storage', onStorage)
  }
}

export const useNewsChoice = (): NewsChoice => useSyncExternalStore(subscribe, read)

export function choose(change: Partial<NewsChoice>): void {
  choice = { ...read(), ...change }
  try {
    window.localStorage.setItem(KEY, JSON.stringify(choice))
  } catch {
    // This page keeps it.
  }
  tell()
}
