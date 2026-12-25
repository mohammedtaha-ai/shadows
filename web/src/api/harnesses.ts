import { queryOptions } from '@tanstack/react-query'
import type { components } from './schema'
import { ApiError, client, unwrap } from './transport'

export const harnessKeys = { list: () => ['harnesses'] }
// Harness capabilities can change, so reads retain normal focus refetching.
export const harnessesQuery = queryOptions({ queryKey: harnessKeys.list(), queryFn: listHarnesses })

export type HarnessInfo = components['schemas']['HarnessInfo']
export type CatalogModel = components['schemas']['CatalogModel']

export function harnessCatalogQuery(kind: string) {
  return queryOptions({
    queryKey: ['harnesses', 'catalog', kind],
    queryFn: () => unwrap(client.GET('/api/harnesses/{kind}/catalog', { params: { path: { kind } } })),
    retry: false,
    staleTime: 60_000,
  })
}

/** `stored` is what the CLI says it holds, which is no proof that it works: `signed_in` needs a turn the
 * provider answered on it. */
export type SignIn = components['schemas']['SignIn']

/** Whether the CLI is signed in, asked of the CLI itself: slower than the list, so never part of it. */
export function harnessAccountQuery(kind: string) {
  return queryOptions({
    queryKey: ['harnesses', 'account', kind],
    queryFn: () => unwrap(client.GET('/api/harnesses/{kind}/account', { params: { path: { kind } } })),
    retry: false,
  })
}

export function catalogUnavailable(error: unknown): boolean {
  return error instanceof ApiError && error.problem.kind === 'daemon' && error.problem.code === 'HARNESS_UNAVAILABLE'
}

/** The CLIs a conversation can run on, with what each remembers and its
 * latest reported limits. */
function listHarnesses(): Promise<HarnessInfo[]> {
  return unwrap(client.GET('/api/harnesses'))
}

/** What Core allows on one harness: its modes in listed order, the mode a new
 * conversation starts in and the allowed mode that asks nothing. */
export type HarnessPolicy = Pick<HarnessInfo, 'modes' | 'initial_mode' | 'unattended_mode'>

/** No decided modes: what a harness absent from the list, or a list not yet
 * read, offers. */
const NO_POLICY: HarnessPolicy = { modes: [], initial_mode: null, unattended_mode: null }

/** The policy of the harness of `kind`; none while the list is unread or lacks it. */
export function policyOf(harnesses: readonly HarnessInfo[] | undefined, kind: string): HarnessPolicy {
  return harnesses?.find((h) => h.kind === kind) ?? NO_POLICY
}

/** How the policy names `mode`; the id itself for a mode it does not list. */
export function modeLabel(policy: HarnessPolicy, mode: string): string {
  return policy.modes.find((m) => m.id === mode)?.label ?? mode
}

/** What the policy says `mode` allows; `null` for a mode it does not list. */
export function modeDescription(policy: HarnessPolicy, mode: string): string | null {
  return policy.modes.find((m) => m.id === mode)?.description ?? null
}
