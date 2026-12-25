import { queryOptions } from '@tanstack/react-query'
import { client, unwrap } from './transport'
import type { components } from './schema'

/** `unreported` are the turns that gave no numbers, which the tokens leave out. The account of a
 * turn that is not `on_subscription` is unknown. */
export type TurnTotals = { turns: number; unreported: number; on_subscription: number; tokens_in: number; tokens_out: number }
export type ProjectUsage = TurnTotals & { project_id: string; name: string }
export type AgentUsage = TurnTotals & { harness: string; model: string }
export type SessionUsage = TurnTotals & { session: 'planner' | 'designer' | 'executor' }
export type ProjectTurns = {
  since: string; total: TurnTotals
  by_project: ProjectUsage[]; by_agent: AgentUsage[]; by_session: SessionUsage[]
}
export type ProviderUsage = components['schemas']['ProviderUsage'] & { unreported: number }
export type ModelUsage = components['schemas']['ModelUsage'] & { unreported: number }
export type UsageReport = { by_provider: ProviderUsage[]; by_model: ModelUsage[]; project_turns: ProjectTurns }
export const usageKeys = {
  all: () => ['aylul-usage'],
  report: (from: string, to: string) => ['aylul-usage', from, to],
}
export function usageQuery(from: string, to: string) {
  return queryOptions({ queryKey: usageKeys.report(from, to), retry: false,
    queryFn: async () => await unwrap(client.GET('/api/aylul/usage', { params: { query: { from, to } } })) as UsageReport,
  })
}
