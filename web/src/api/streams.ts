// The tab's one event connection: its address and the replacement of its subscription set.
// The connection handle travels only in the PUT body, never in a URL.
import type { components } from './schema'
import { client, DAEMON_URL, unwrap } from './transport'

export { BUILT_FOR } from './protocols.generated'
export type Subscriptions = components['schemas']['StreamSubscriptions']
export type StreamFrame = components['schemas']['StreamFrame']

export const streamsUrl = (): string => `${DAEMON_URL}/api/streams`

/** Replaces the connection's whole desired set at `revision`; Core answers the revision it holds. */
export function replaceSubscriptions(body: Subscriptions, signal: AbortSignal): Promise<{ revision: number }> {
  return unwrap(client.PUT('/api/streams/subscriptions', { body, signal }))
}
