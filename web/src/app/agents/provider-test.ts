import { tr } from '@/i18n'
import type { ProviderTestOutcome } from '@/api/aylul-profiles'

export function testLine(outcome: ProviderTestOutcome, providerName: string): { kind: 'ok' | 'error'; text: string } {
  if (outcome.ok) return { kind: 'ok', text: outcome.listed ? tr('agents.keyWorksChooseTheModelsToAdd') : tr('agents.keyWorksThisProviderDoesNotList') }
  const text = outcome.reason === 'key_refused' ? tr('agents.theProviderRefusedThisKey') :
    outcome.reason === 'unreachable' ? tr('agents.couldNotReachCheckYourConnectionAnd', { providerName }) : outcome.message || tr('agents.theTestFailed')
  return { kind: 'error', text }
}
