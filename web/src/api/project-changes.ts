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
  /** The files are the conversation's own work, and not in the person's before they take it in. */
  readonly own: OwnChange | null
  /** Written in the person's files after they had ended their permission. */
  readonly permissionOver: boolean
}

/** What a turn left in the conversation's own work, or, with neither `result` nor `unsettled`, is about to write there. */
export interface OwnChange {
  readonly work: string
  /** The commit the person decides about; null while files hold both versions. */
  readonly result: string | null
  /** The files that hold the person's version beside the agent's. */
  readonly unsettled: readonly string[]
  /** The card of the turn's end says what this note said. */
  readonly told: boolean
  /** Why it is in a copy where the person had chosen otherwise, or their choice cannot be read. */
  readonly apart: WhyApart | null
}

export type WhyApart = 'permission_ended' | 'other_files' | 'unreadable_setting'
const APART: readonly WhyApart[] = ['permission_ended', 'other_files', 'unreadable_setting']

/** Why no copy of the project will do for a change. */
export type NoCopy = 'unsaved' | 'ignored' | 'not_git' | 'no_commit'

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
    own: ownOf(from.own),
    permissionOver: from.permission_over === true,
  }
}

function ownOf(value: unknown): OwnChange | null {
  const own = value as Partial<OwnChange> | null | undefined
  if (typeof own?.work !== 'string') return null
  return {
    work: own.work,
    result: typeof own.result === 'string' ? own.result : null,
    unsettled: texts(own.unsettled),
    told: own.told === true,
    apart: APART.find(why => why === own.apart) ?? null,
  }
}

/** What Shadows asks for when no copy will do: the files an agent wants to change in the person's own folder, and the
 * files that stand in the way of a copy. `why` is null for a reason this page does not know. Null for any other question. */
export function readAskedPermission(card: ThreadEntry['card']): { paths: string[]; why: NoCopy | null; files: string[] } | null {
  const asked = card?.permission as { paths?: unknown; why?: { kind?: unknown; files?: unknown } } | null | undefined
  if (!Array.isArray(asked?.paths)) return null
  const known: readonly NoCopy[] = ['unsaved', 'ignored', 'not_git', 'no_commit']
  return { paths: texts(asked.paths), why: known.find(kind => kind === asked.why?.kind) ?? null, files: texts(asked.why?.files) }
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
