// One job: the one reading of how every project stands, and asking for it again.
import { queryOptions, type QueryClient } from '@tanstack/react-query'
import { askAgain } from './ask-again'
import { retryLost } from './error'
import type { components } from './schema'
import { client, unwrap } from './transport'

type Schemas = components['schemas']

/** Every project at one moment. All times are in Unix seconds. */
export type Standing = Schemas['Standing']
export type ProjectStanding = Schemas['ProjectStanding']
export type StandingWaiting = Schemas['StandingWaiting']
export type StandingWorking = Schemas['StandingWorking']
export type StandingStopped = Schemas['StandingStopped']
export type StandingUnsettled = Schemas['StandingUnsettled']
/** Where a row is answered or opened; what does not apply is null. */
export type StandingPlace = Schemas['StandingPlace']
export type StandingPart = Schemas['StandingPart']
/** A part whose rows are missing, not absent. */
export type UnreadPart = Schemas['UnreadPart']

const standingKey = ['standing'] as const

/** Silence sends no event, and an agent goes quiet in silence: so it is read once a minute too, while
 * the page is visible. */
export const standingQuery = queryOptions({
  queryKey: standingKey,
  queryFn: () => unwrap(client.GET('/api/standing')),
  // A hidden page holds its second try until it is shown again, and every later event would wait on it.
  retry: (failures, error) => document.visibilityState !== 'hidden' && retryLost(failures, error),
  refetchInterval: 60_000,
  refetchIntervalInBackground: false,
})

export const invalidateStanding = (client: QueryClient): Promise<void> => askAgain(client, standingKey)
