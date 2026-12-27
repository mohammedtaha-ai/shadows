// One job: how a plan version's state reads to a person.

import { tr } from '@/i18n'
import type { Plan } from '@/api/workflows'

/** "Draft v2", or "Approved v1": the client shows `Frozen` as Approved. */
export function stateLabel(plan: Pick<Plan, 'state' | 'version'>): string {
  return `${plan.state === 'Frozen' ? tr('workflows.approved') : tr('workflows.draft')} v${plan.version}`
}
