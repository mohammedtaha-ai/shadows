// One job: how a plan version's state reads to a person.

import type { Plan } from '@/api/workflows'
import { useMessages } from '@/i18n'
import { workflowsMessages } from './messages'

/** "Draft v2", or "Approved v1", in the chosen language: the client shows `Frozen` as Approved. */
export function useStateLabel(): (plan: Pick<Plan, 'state' | 'version'>) => string {
  const t = useMessages(workflowsMessages)
  return (plan) => t(plan.state === 'Frozen' ? 'planApproved' : 'planDraft', { version: plan.version })
}

/** The English wording, for screens that are not translated yet. */
export function stateLabel(plan: Pick<Plan, 'state' | 'version'>): string {
  return `${plan.state === 'Frozen' ? 'Approved' : 'Draft'} v${plan.version}`
}
