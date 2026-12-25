// One job: how far each project has come and what came since the person last looked, as Core reads it.
import { queryOptions, type QueryClient } from '@tanstack/react-query'
import { askAgain } from './ask-again'
import type { StandsOver } from './runs'
import type { components } from './schema'
import { client, unwrap } from './transport'

type Schemas = components['schemas']

/** Every project at one moment. All times are in Unix seconds; `upto` is what the next look begins after. */
export type Recent = Omit<Schemas['Recent'], 'projects'> & { projects: ProjectRecent[] }

/** `changes` is null for a project whose last look was not named; every other null is explained by `unread`,
 * or says that nobody worked here yet. */
export type ProjectRecent = Omit<Schemas['ProjectRecent'], 'changes'> & {
  changes: (Omit<Schemas['RecentChanges'], 'items'> & { items: RecentChange[] }) | null
}

/** Something that happened and still is so. Core sends what a done task's mark stands over, null for every
 * other kind; the document does not name that field yet, so it is added here. */
export type RecentChange = Schemas['RecentChange'] & { stands_over: StandsOver | null }

export type RecentPart = Schemas['RecentPart']

const recentKey = ['recent'] as const

/** `since` names the projects whose changes are asked for and where the last look at each ended:
 * `<project id>@<upto>`, with commas between them. */
export const recentQuery = (since: string) => queryOptions({
  queryKey: [...recentKey, since],
  queryFn: () => unwrap(client.GET('/api/recent', since === '' ? {} : { params: { query: { since } } })) as Promise<Recent>,
})

export const invalidateRecent = (client: QueryClient): Promise<void> => askAgain(client, recentKey)
