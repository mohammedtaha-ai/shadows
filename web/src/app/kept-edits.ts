// One job: text typed into a project's files and not saved, in this browser's storage, one record for
// each file of each project.
//
// The rules are those of kept-words.ts: a record is written to disk as the text is typed, and goes the
// moment the text is saved or dropped, its project is removed, or 30 days after it last changed. When
// storage is full or blocked `kept` is false: this window still holds the text, and must say so. Files
// have room of their own, so a large one never leaves a message without any.

import { useCallback, useMemo, useSyncExternalStore } from 'react'
import type { Attempt } from '@/api/command-id'

export interface Edit {
  readonly text: string
  /** The digest of the file it was typed over; null where there was none. */
  readonly base: string | null
  /** The save of this very text that has not ended well: pressed again, it is the same save. */
  readonly save: Attempt | null
}

export interface FileEdit {
  /** The text not saved yet; null when the file is as the disk has it. */
  readonly edit: Edit | null
  /** Texts set down for another one, newest last, until the person brings them back or drops them. */
  readonly aside: readonly string[]
  /** Whether a reload would find both. */
  readonly kept: boolean
}

const PREFIX = 'shadows.unsaved.'
const KEPT_MS = 30 * 24 * 60 * 60 * 1000
/** Characters for all files together: half of what a browser allows. */
const ROOM = 2_500_000
const NOTHING: FileEdit = { edit: null, aside: [], kept: true }
const empty = ({ edit, aside }: FileEdit) => edit === null && aside.length === 0

/** What this window holds, by key. */
const held = new Map<string, FileEdit>()
/** The record this window last read or wrote, by key. */
const seen = new Map<string, string | null>()
const listeners = new Set<() => void>()

const keyOf = (projectId: string, path: string) => PREFIX + JSON.stringify([projectId, path])

/** The project and the path a key names; null for a key of another shape. */
function placeOf(key: string): readonly [string, string] | null {
  try {
    const place: unknown = JSON.parse(key.slice(PREFIX.length))
    return Array.isArray(place) && typeof place[0] === 'string' && typeof place[1] === 'string' ? [place[0], place[1]] : null
  } catch { return null }
}

const isObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value)

function readEdit(value: unknown): Edit | null {
  if (!isObject(value) || typeof value.text !== 'string' || (value.base !== null && typeof value.base !== 'string')) return null
  const { save } = value
  return { text: value.text, base: value.base, save: isObject(save) && typeof save.fingerprint === 'string' && typeof save.commandId === 'string'
    ? { fingerprint: save.fingerprint, commandId: save.commandId } : null }
}

/** A record as it was written; null for anything else, and for one past its days. */
function parse(raw: string | null): FileEdit | null {
  if (raw === null) return null
  let value: unknown
  try { value = JSON.parse(raw) } catch { return null }
  if (!isObject(value) || typeof value.at !== 'number' || Date.now() - value.at > KEPT_MS) return null
  const aside = Array.isArray(value.aside) ? value.aside.filter(text => typeof text === 'string') : []
  const found = { edit: readEdit(value.edit), aside, kept: true }
  return empty(found) ? null : found
}

const keys = () => Object.keys(localStorage).filter(key => key.startsWith(PREFIX))

function at(key: string): FileEdit {
  const known = held.get(key)
  if (known !== undefined) return known
  let raw: string | null = null
  try {
    raw = localStorage.getItem(key)
    if (raw !== null && parse(raw) === null) { localStorage.removeItem(key); raw = null }
  } catch { /* A blocked storage kept nothing. */ }
  const found = parse(raw) ?? NOTHING
  seen.set(key, raw)
  held.set(key, found)
  return found
}

/** Writes the record and answers what now stands. */
function write(key: string, next: FileEdit): FileEdit {
  try {
    const now = localStorage.getItem(key)
    if (now !== null && now !== seen.get(key)) {
      // Another window typed here and this one was not told yet: its text is set down, never lost.
      const other = parse(now)?.edit?.text
      if (other !== undefined && other !== next.edit?.text) next = { ...next, aside: [...next.aside, other] }
    }
    if (empty(next)) {
      localStorage.removeItem(key)
      seen.set(key, null)
      return NOTHING
    }
    const raw = JSON.stringify({ edit: next.edit, aside: next.aside, at: Date.now() })
    const others = keys().reduce((sum, other) => other === key ? sum : sum + (localStorage.getItem(other)?.length ?? 0), 0)
    if (others + raw.length > ROOM) return { ...next, kept: false }
    localStorage.setItem(key, raw)
    seen.set(key, raw)
    return { ...next, kept: true }
  } catch {
    return { ...next, kept: empty(next) }
  }
}

const tell = () => listeners.forEach(listener => listener())

/** Another window changed a record. Text that is only here is never replaced. */
function hear(event: StorageEvent) {
  if (event.key === null || !event.key.startsWith(PREFIX)) return
  seen.set(event.key, event.newValue)
  if (held.get(event.key)?.kept === false) return
  held.set(event.key, parse(event.newValue) ?? NOTHING)
  tell()
}

/** A page that closes takes with it what no storage held. */
function warn(event: BeforeUnloadEvent) {
  if ([...held.values()].some(one => !one.kept)) event.preventDefault()
}

function subscribe(listener: () => void) {
  if (listeners.size === 0) {
    window.addEventListener('storage', hear)
    window.addEventListener('beforeunload', warn)
  }
  listeners.add(listener)
  return () => { listeners.delete(listener) }
}

/** What is held for one file now. */
export const fileEdit = (projectId: string, path: string): FileEdit => at(keyOf(projectId, path))

/** Changes what is held for one file; nothing left of it leaves no record. */
export function changeFileEdit(projectId: string, path: string, next: Partial<Omit<FileEdit, 'kept'>>): void {
  const key = keyOf(projectId, path)
  held.set(key, write(key, { ...at(key), ...next }))
  tell()
}

export function useFileEdit(projectId: string, path: string): FileEdit {
  return useSyncExternalStore(subscribe, useCallback(() => fileEdit(projectId, path), [projectId, path]))
}

function unsavedIn(projectId: string): string[] {
  let stored: string[] = []
  try { stored = keys() } catch { /* Then only this window's own are known. */ }
  return [...new Set([...stored, ...held.keys()])].flatMap(key => {
    const place = placeOf(key)
    return place !== null && place[0] === projectId && at(key).edit !== null ? [place[1]] : []
  }).sort()
}

/** The project's files that hold text not saved, by path. */
export function useUnsavedFiles(projectId: string): readonly string[] {
  // No path holds a line end, so the joined list is a value that is equal when the files are.
  const joined = useSyncExternalStore(subscribe, useCallback(() => unsavedIn(projectId).join('\n'), [projectId]))
  return useMemo(() => joined === '' ? [] : joined.split('\n'), [joined])
}

/** The project was removed, and the unsaved text of its files goes with it. */
export function forgetEdits(projectId: string): void {
  let stored: string[] = []
  try { stored = keys() } catch { /* Nothing was kept. */ }
  for (const key of new Set([...stored, ...held.keys()])) {
    if (placeOf(key)?.[0] !== projectId) continue
    try { localStorage.removeItem(key) } catch { /* Nothing was kept. */ }
    seen.set(key, null)
    held.set(key, NOTHING)
  }
  tell()
}
