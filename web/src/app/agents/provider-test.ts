import type { ProviderTestOutcome } from '@/api/aylul-profiles'
import type { AgentsText } from './messages'

export function testLine(outcome: ProviderTestOutcome, providerName: string, t: AgentsText): { kind: 'ok' | 'error'; text: string } {
  if (outcome.ok) return { kind: 'ok', text: outcome.listed ? t('testOkListed') : t('testOkUnlisted') }
  const text = outcome.reason === 'key_refused' ? t('testRefused') :
    outcome.reason === 'unreachable' ? t('testUnreachable', { name: providerName }) : outcome.message || t('testFailed')
  return { kind: 'error', text }
}
