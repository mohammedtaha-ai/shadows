// One job: what Core says of project files an agent changed itself: which, why, and how much could go wrong.

import type { components } from './schema'
import type { ThreadEntry } from './threads'

export type ChangeRule = components['schemas']['TierRule']

/** Why one file, or the whole change, stands where it does. */
export interface ChangeReason {
  readonly path: string | null
  readonly rule: ChangeRule
}

/** How much could go wrong with a change, as Core weighed it. */
export interface ChangeWeight {
  readonly tier: components['schemas']['Tier']
  readonly reasons: readonly ChangeReason[]
  /** The files that are gone. */
  readonly gone: readonly string[]
  /** How many files were weighed by their names alone. */
  readonly byName: number
}

export interface ProjectChange {
  readonly paths: readonly string[]
  /** How many more files there are than `paths` names. */
  readonly more: number
  readonly reason: string | null
  /** Nobody knows who changed them. */
  readonly unknownWriter: boolean
  /** The agent said that it would change them, and nothing shows that it did. */
  readonly onlySaid: boolean
  /** Null on a card written before Core weighed a change. */
  readonly weight: ChangeWeight | null
}

type Card = NonNullable<ThreadEntry['card']>
const TIERS: readonly unknown[] = ['words', 'ordinary', 'shared', 'guarded'] satisfies ChangeWeight['tier'][]

const texts = (value: unknown): string[] =>
  Array.isArray(value) ? value.filter((one): one is string => typeof one === 'string') : []
const count = (value: unknown): number => typeof value === 'number' ? value : 0

function reasonsOf(value: unknown): ChangeReason[] {
  if (!Array.isArray(value)) return []
  return (value as (Partial<ChangeReason> | null)[]).flatMap(one => typeof one?.rule === 'string'
    ? [{ rule: one.rule, path: typeof one.path === 'string' ? one.path : null }] : [])
}

/** The card of a `ProjectChange` entry; what is missing or unreadable is left empty. */
export function readProjectChange(card: ThreadEntry['card']): ProjectChange {
  const from: Card = card ?? {}
  return {
    paths: texts(from.paths),
    more: count(from.more),
    reason: typeof from.reason === 'string' && from.reason !== '' ? from.reason : null,
    unknownWriter: from.by === 'unknown',
    onlySaid: from.written === false,
    weight: TIERS.includes(from.tier) ? {
      tier: from.tier as ChangeWeight['tier'],
      reasons: reasonsOf(from.reasons),
      gone: texts(from.gone),
      byName: count(from.by_name),
    } : null,
  }
}

/** What Shadows' own question is about: the files where a mistake could do harm, one reason a line.
 * Null for a question an agent asked. */
export function readAskedChange(card: ThreadEntry['card']): { reasons: ChangeReason[]; more: number } | null {
  const change = card?.change as { files?: unknown; more?: unknown } | null | undefined
  if (!Array.isArray(change?.files)) return null
  const files = change.files as ({ path?: unknown; rules?: unknown } | null)[]
  const reasons = files.flatMap(file => typeof file?.path === 'string'
    ? texts(file.rules).map(rule => ({ path: file.path as string, rule: rule as ChangeRule })) : [])
  return { reasons, more: count(change.more) }
}
