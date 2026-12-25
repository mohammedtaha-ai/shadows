// One job: what this browser was already told, so that each change is told once.
import type { NewsItem } from './news'

/** Every tab reads and writes the one ledger. Times are in Unix seconds. */
export interface Ledger {
  /** When the person turned notifications on: nothing from before is news. */
  readonly from: number
  readonly readAt: number
  readonly known: Readonly<Record<string, { readonly at: number; readonly gone?: number }>>
  /** The latest notification, which what follows close behind joins. */
  readonly told: { readonly tag: string; readonly at: number; readonly ids: readonly string[] } | null
}

export interface Taken {
  readonly items: readonly NewsItem[]
  readonly readAt: number
  /** Nothing was unread: what is missing is gone. */
  readonly whole: boolean
}

/** What comes this close behind a notification joins it. */
const BURST = 30
/** What is gone this long does not come back. */
const FORGET = 30 * 86_400

export function begin({ items, readAt }: Taken): Ledger {
  return { from: readAt, readAt, known: Object.fromEntries(items.map(item => [item.id, { at: item.at }])), told: null }
}

/** Takes one reading in, and answers the one notification it calls for, if any. */
export function take(ledger: Ledger, reading: Taken, wanted: (item: NewsItem) => boolean, now: number) {
  // Another tab took a later one: this one could only bring back what was answered.
  if (reading.readAt < ledger.readAt) return { ledger, tell: null }
  const standing = new Set(reading.items.map(item => item.id))
  const known = { ...ledger.known }
  if (reading.whole) {
    for (const [id, was] of Object.entries(known)) {
      if (standing.has(id)) continue
      if (was.gone === undefined) known[id] = { ...was, gone: reading.readAt }
      else if (reading.readAt - was.gone > FORGET) delete known[id]
    }
  }
  const fresh = new Set<string>()
  for (const item of reading.items) {
    const was = known[item.id]
    const isNew = was === undefined ? item.at >= ledger.from : item.at > was.at && (!item.moves || was.gone !== undefined)
    // What the person did not choose is known from here on too: it is not told late.
    if (isNew && wanted(item)) fresh.add(item.id)
    known[item.id] = { at: Math.max(item.at, was?.at ?? 0) }
  }
  const taken = { ...ledger, readAt: reading.readAt, known }
  if (fresh.size === 0) return { ledger: taken, tell: null }
  const joins = ledger.told !== null && now - ledger.told.at < BURST ? ledger.told : null
  for (const id of joins?.ids ?? []) fresh.add(id)
  const items = reading.items.filter(item => fresh.has(item.id))
  const told = { tag: joins?.tag ?? `news:${now}:${items[0]!.id}`, at: joins?.at ?? now, ids: items.map(item => item.id) }
  return { ledger: { ...taken, told }, tell: { tag: told.tag, items } }
}
