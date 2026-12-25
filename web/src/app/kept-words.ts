// One job: unsent words in this browser's storage, one record for each place they were written at.
//
// They are written to disk although they may name private things: every sent message already lies on
// this machine in plain text, and words lost to a reload cost the person more. A record goes the
// moment its words are sent or cleared or their conversation is deleted, or 30 days after they last
// changed. When storage is full or blocked the answer is `kept: false`: the page still holds the
// words, and must say so.

import type { Attempt } from '@/api/command-id'
import type { ScreenScope } from '@/api/design-targets'

/** Whom a draft's text is for, so it comes back addressed as it was. */
export interface DraftChoices {
  readonly harness: string
  readonly role: string
  /** Undefined while the draft follows the screens its link names. */
  readonly targets: ScreenScope[] | undefined
}

export interface KeptWords {
  readonly text: string
  /** How many pictures stood with the words. Pictures are not kept: a return can only say they are gone. */
  readonly pictures?: number
  /** The command of these words' send that has not ended well: the same words sent again are the same message. */
  readonly pending?: Attempt | null
  /** Spoken words inside the text, each with the command it was sent by, if any. */
  readonly waiting?: readonly (readonly [string, Attempt | null])[]
  /** The plan a first message was about. */
  readonly planId?: string
  readonly choices?: DraftChoices
  /** The command that makes a draft's conversation, once it was asked for. */
  readonly create?: Attempt | null
  /** What a note is on, as the page that keeps it wrote it: that page checks it when it reads it back. */
  readonly about?: unknown
}

export interface Written {
  /** What now stands: the given text, under another window's when that one was not heard of yet. */
  readonly text: string
  /** Whether a reload would find it. */
  readonly kept: boolean
}

const PREFIX = 'shadows.unsent.'
const THREAD = 'thread:'
const DRAFT = 'draft:'
const CARD = 'card:'
const SETTING = 'setting:'
const NOTE = 'note:'
/** The place of a conversation's words. */
export const threadPlace = (threadId: string) => THREAD + threadId
/** The place of a draft's words; `about` is JSON that names its project or agent. */
export const draftPlace = (about: string) => DRAFT + about
/** The place of words written on a card of a conversation, such as why its proposal is declined; `about` names the card. */
export const cardPlace = (threadId: string, about: string) => `${CARD}${threadId}:${about}`
/** The place of what a person asks for when they send a work back to its agent. */
export const workPlace = (workId: string) => `work:${workId}`
/** The place of the command that sends a work back, from its press until its answer. */
export const sendingPlace = (workId: string) => `sending:${workId}`
/** The place of one note on lines of a work's files. Each has its own, so that two windows never write over each other's. */
export const notePlace = (workId: string, note: string) => `${NOTE}${workId}:${note}`
/** The place of a person's reason for letting a work in over its checks. */
export const overrulePlace = (workId: string) => `overrule:${workId}`
/** The place of what a person says they changed in a work they finish themselves. */
export const readyPlace = (workId: string) => `ready:${workId}`
/** The place of a person's reason for marking a work's task done over its checks. */
export const donePlace = (workId: string) => `done:${workId}`
/** The place of a project's setting that is typed and not saved yet; `part` names the field. */
export const settingPlace = (projectId: string, part: string) => `${SETTING}${projectId}:${part}`
const KEPT_MS = 30 * 24 * 60 * 60 * 1000
/** Characters for all places together: a fifth of what a browser allows, so its other choices still fit. */
const ROOM = 1_000_000

/** The record this window last read, wrote or was told of, by key. */
const seen = new Map<string, string | null>()
const listeners = new Map<string, Set<(words: KeptWords | null) => void>>()
let swept = false

const isObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value)

function readAttempt(value: unknown): Attempt | null {
  return isObject(value) && typeof value.fingerprint === 'string' && typeof value.commandId === 'string'
    ? { fingerprint: value.fingerprint, commandId: value.commandId } : null
}

function readChoices(value: unknown): DraftChoices | undefined {
  if (!isObject(value) || typeof value.harness !== 'string' || typeof value.role !== 'string') return undefined
  const targets = Array.isArray(value.targets) && value.targets.every(target =>
    isObject(target) && isObject(target.screen) && typeof target.screen.id === 'string') ? value.targets as ScreenScope[] : undefined
  return { harness: value.harness, role: value.role, targets }
}

/** A record as it was written; `null` for anything else, and for one past its days. */
function parse(raw: string | null): KeptWords | null {
  if (raw === null) return null
  let value: unknown
  try { value = JSON.parse(raw) } catch { return null }
  if (!isObject(value) || typeof value.text !== 'string') return null
  if (typeof value.at !== 'number' || Date.now() - value.at > KEPT_MS) return null
  return {
    text: value.text,
    pictures: typeof value.pictures === 'number' ? value.pictures : 0,
    pending: readAttempt(value.pending),
    waiting: Array.isArray(value.waiting) ? value.waiting.flatMap(item =>
      Array.isArray(item) && typeof item[0] === 'string' ? [[item[0], readAttempt(item[1])] as const] : []) : [],
    planId: typeof value.planId === 'string' ? value.planId : undefined,
    choices: readChoices(value.choices),
    create: readAttempt(value.create),
    about: value.about,
  }
}

const keys = () => Object.keys(localStorage).filter(key => key.startsWith(PREFIX))

/** Places nobody returns to would keep their words for ever. */
function sweep() {
  if (swept) return
  swept = true
  for (const key of keys()) if (parse(localStorage.getItem(key)) === null) localStorage.removeItem(key)
}

/** The words kept at `place`, from this window or another. */
export function readWords(place: string): KeptWords | null {
  try {
    sweep()
    const raw = localStorage.getItem(PREFIX + place)
    seen.set(PREFIX + place, raw)
    return parse(raw)
  } catch {
    return null
  }
}

/** Both texts, unless one already holds the other. */
export function joinWords(first: string, second: string): string {
  if (second.includes(first)) return second
  return first.includes(second) ? first : `${first}\n\n${second}`
}

/** Keeps `words` at `place`; words with neither text nor pictures leave nothing behind. */
export function writeWords(place: string, words: KeptWords): Written {
  const key = PREFIX + place
  let { text } = words
  try {
    const now = localStorage.getItem(key)
    // Another window wrote here and this one was not told yet: nobody's words go under.
    if (now !== null && now !== seen.get(key)) text = joinWords(parse(now)?.text ?? '', text)
    if (text === '' && !words.pictures) {
      localStorage.removeItem(key)
      seen.set(key, null)
      return { text, kept: true }
    }
    const raw = JSON.stringify({ ...words, text, at: Date.now() })
    const others = keys().reduce((sum, other) => other === key ? sum : sum + (localStorage.getItem(other)?.length ?? 0), 0)
    if (others + raw.length > ROOM) return { text, kept: false }
    localStorage.setItem(key, raw)
    seen.set(key, raw)
    return { text, kept: true }
  } catch {
    return { text, kept: text === '' }
  }
}

function forget(key: string) {
  try { localStorage.removeItem(key) } catch { /* A blocked storage kept nothing. */ }
  seen.set(key, null)
  listeners.get(key)?.forEach(listener => listener(null))
}

/** The conversation was deleted, and its unsent words go with it. Archiving it keeps them. */
export function forgetThread(threadId: string): void {
  forget(PREFIX + threadPlace(threadId))
  for (const card of places(CARD)) if (threadOfCard(card) === threadId) forget(PREFIX + CARD + card)
}

/** The project was removed. Its conversations went before it; what is left are its drafts and its unsaved settings. */
export function forgetProject(projectId: string): void {
  for (const place of places(DRAFT)) {
    let about: unknown
    try { about = JSON.parse(place) } catch { continue }
    if (isObject(about) && about.projectId === projectId) forget(PREFIX + draftPlace(place))
  }
  for (const place of places(SETTING)) if (place.startsWith(`${projectId}:`)) forget(PREFIX + SETTING + place)
}

/** The conversations this browser keeps words for. */
export const threadsWithWords = (): string[] => [...new Set([...places(THREAD), ...places(CARD).map(threadOfCard)])]

/** The notes this browser keeps on a work's files, by the ids they were given. */
export const notesKept = (workId: string): string[] => places(notePlace(workId, ''))

/** Hears that another window wrote or let go of a note on this work's files. */
export function watchNotes(workId: string, listener: () => void): () => void {
  const heard = (event: StorageEvent) => { if (event.key === null || event.key.startsWith(PREFIX + notePlace(workId, ''))) listener() }
  window.addEventListener('storage', heard)
  return () => window.removeEventListener('storage', heard)
}

const threadOfCard = (card: string) => card.slice(0, card.indexOf(':'))

function places(kind: string): string[] {
  try {
    return keys().filter(key => key.startsWith(PREFIX + kind)).map(key => key.slice(PREFIX.length + kind.length))
  } catch {
    return []
  }
}

function hear(event: StorageEvent) {
  if (event.key === null || !listeners.has(event.key)) return
  const words = readWords(event.key.slice(PREFIX.length))
  listeners.get(event.key)?.forEach(listener => listener(words))
}

/** Hears what another window writes at `place`: `null` once it sent or cleared the words. */
export function watchWords(place: string, listener: (words: KeptWords | null) => void): () => void {
  const key = PREFIX + place
  if (listeners.size === 0 && typeof window !== 'undefined') window.addEventListener('storage', hear)
  const heard = listeners.get(key) ?? new Set()
  listeners.set(key, heard.add(listener))
  return () => { heard.delete(listener) }
}
