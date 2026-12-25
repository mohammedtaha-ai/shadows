// @vitest-environment happy-dom
import { QueryClient, QueryObserver } from '@tanstack/react-query'
import { afterEach, expect, it, vi } from 'vitest'
import { ApiError, requestDefaults } from './error'
import { invalidateStanding, standingQuery } from './standing'

afterEach(() => { vi.restoreAllMocks() })

const settled = () => new Promise(resolve => setTimeout(resolve, 0))

/** A daemon whose readings end when told, watched as a page watches it. */
function watched() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const open: ((value: unknown) => void)[] = []
  const options = { ...standingQuery, refetchInterval: false as const, queryFn: () => new Promise<never>(resolve => { open.push(resolve as (value: unknown) => void) }) }
  const release = new QueryObserver(client, options).subscribe(() => {})
  let ended = 0
  return {
    client,
    begun: () => open.length,
    end: async () => { open[ended++]!({ read_at: ended, projects: [], unread: [] }); await settled() },
    stop: () => { release(); client.clear() },
  }
}

it('answers a burst of events with one more reading, begun after the one they interrupted', async () => {
  const daemon = watched()
  // The first reading is under way and may have passed what these events announce.
  for (let event = 0; event < 10; event++) void invalidateStanding(daemon.client)
  await settled()
  expect(daemon.begun()).toBe(1)
  await daemon.end()
  expect(daemon.begun()).toBe(2)
  // One more event while the second runs is not lost either.
  void invalidateStanding(daemon.client)
  await daemon.end()
  expect(daemon.begun()).toBe(3)
  await daemon.end()
  expect(daemon.begun()).toBe(3)
  daemon.stop()
})

it('reads at the next event after one lost reading, though the page is hidden', async () => {
  vi.spyOn(document, 'visibilityState', 'get').mockReturnValue('hidden')
  const client = new QueryClient({ defaultOptions: requestDefaults })
  let down = true
  const queryFn = () => down ? Promise.reject(new ApiError({ kind: 'unreachable' }, 'The daemon is away.', { method: 'GET' }))
    : Promise.resolve({ read_at: 1, projects: [], unread: [] })
  const watch = new QueryObserver(client, { ...standingQuery, refetchInterval: false, queryFn })
  const release = watch.subscribe(() => {})
  await settled()
  expect(watch.getCurrentResult().error?.message).toBe('The daemon is away.')
  down = false
  await invalidateStanding(client)
  expect(watch.getCurrentResult().data?.read_at).toBe(1)
  release()
  client.clear()
})
