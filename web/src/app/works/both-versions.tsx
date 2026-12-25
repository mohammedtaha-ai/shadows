// One job: what of the person's newest files came into a work that changed the same lines, and who chooses between the two versions.

import { GitMerge } from 'lucide-react'
import type { BroughtIn } from '@/api/works'
import { useMessages } from '@/i18n'
import { Sentence } from '../sentence'
import { PathList } from './name-list'
import { reviewMessages } from './review-messages'

export function BothVersions({ brought, prefix, yours }: {
  brought: BroughtIn
  prefix: string
  /** The person took the work over, so the choice is theirs. */
  yours: boolean
}) {
  const t = useMessages(reviewMessages)
  const { settled, both, taken, own } = brought
  // Once settled, only what was passed over still has something to tell.
  if (settled && taken.length === 0) return null
  const chooses = t(yours ? 'bothYours' : 'bothAgents')
  return (
    <div data-both-versions className="flex items-start gap-2 rounded-lg border border-warning/40 bg-warning/10 p-3 text-sm">
      <GitMerge aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
      <div className="min-w-0 space-y-2">
        <p>{t('both')}</p>
        {!settled && both.length > 0 && <div className="space-y-1"><p>{chooses}</p><PathList label={chooses} prefix={prefix} paths={both} /></div>}
        {taken.length > 0 && <div className="space-y-1">
          <p><Sentence text={t('taken')} values={{ commit: own.slice(0, 7) }} /></p>
          <PathList label={t('taken', { commit: own.slice(0, 7) })} prefix={prefix} paths={taken} />
        </div>}
      </div>
    </div>
  )
}
