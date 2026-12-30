import { queryOptions } from '@tanstack/react-query'
import { client, unwrap } from './transport'
import type { components } from './schema'

export type UsageReport = components['schemas']['UsageReport']
export type UsageTotals = components['schemas']['UsageTotals']
export type UsageDay = components['schemas']['UsageDay']
export type UsageAgent = components['schemas']['UsageAgent']
export const usageKeys = {
  all: () => ['aylul-usage'],
  report: (from: string, to: string, timeZone: string) => ['aylul-usage', from, to, timeZone],
}
/** `timeZone` is the IANA zone whose midnights part the report's days. */
export function usageQuery(from: string, to: string, timeZone: string) {
  return queryOptions({ queryKey: usageKeys.report(from, to, timeZone), retry: false,
    queryFn: () => unwrap(client.GET('/api/aylul/usage', { params: { query: { from, to, time_zone: timeZone } } })),
  })
}
