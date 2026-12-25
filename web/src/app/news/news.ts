// One job: which rows of the day a person away from the page may be told of, each under one lasting name.
import type { StandingPlace, StandingStopped, StandingUnsettled, StandingWaiting } from '@/api/standing'
import { type Day, type Placed, rowId } from '@/app/home'

/** What a person chooses by: an agent cannot go on without them, one stopped, or there is work to look at. */
export type NewsKind = 'needs' | 'stops' | 'ready'

export type NewsRow =
  | { readonly list: 'waiting'; readonly item: StandingWaiting }
  | { readonly list: 'stopped'; readonly item: StandingStopped }
  | { readonly list: 'unsettled'; readonly item: StandingUnsettled }

export interface NewsItem {
  readonly id: string
  readonly kind: NewsKind
  /** When it came to stand so, in Unix seconds. */
  readonly at: number
  /** Its time moves while it stands, as when the person edits a plan: only its return is new. */
  readonly moves: boolean
  readonly project: Placed<unknown>['project']
  readonly row: NewsRow
}

/** What an agent asks, writes or hands back; every other thing that waits is a finished piece to look at. */
const ASKED: readonly StandingWaiting['kind'][] = ['permission', 'question', 'message', 'conflict', 'handed_back']

/** In the order of the day. Work that goes on is no news, a quiet agent's either. */
export function newsOf(day: Day): NewsItem[] {
  return [
    ...day.waiting.map(({ project, item }): NewsItem => ({
      id: rowId(item.kind, item.at), kind: ASKED.includes(item.kind) ? 'needs' : 'ready', at: item.since, moves: item.kind === 'plan',
      project, row: { list: 'waiting', item },
    })),
    ...day.stopped.map(({ project, item }): NewsItem => ({
      id: rowId('stopped', item.at), kind: 'stops', at: item.ended_at, moves: false, project, row: { list: 'stopped', item },
    })),
    ...day.unsettled.map(({ project, item }): NewsItem => ({
      // One finished try is one thing, whatever its checks say after; a done task that broke is another.
      id: rowId(item.kind === 'no_longer_holds' ? item.kind : 'finished', item.at), kind: 'ready', at: item.since, moves: true,
      project, row: { list: 'unsettled', item },
    })),
  ]
}

/** The kind `placeOf` asks for: a row without one of its own goes by its list. */
export const kindAt = (row: NewsRow): { kind: string; at: StandingPlace } =>
  ({ kind: row.list === 'waiting' ? row.item.kind : row.list, at: row.item.at })
