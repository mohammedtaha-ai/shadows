// One job: what an agent's last try did to the result from before it, when that try ended without one.

import { CircleAlert } from 'lucide-react'
import type { WorkChanges } from '@/api/works'
import { useMessages } from '@/i18n'
import { sameCommit } from './evidence'
import { reviewMessages } from './review-messages'

export function LaterTry({ commit, changes }: {
  /** The result from before. */
  commit: string
  /** Undefined until it is read: then nothing is said of what the try left. */
  changes: WorkChanges | undefined
}) {
  const t = useMessages(reviewMessages)
  const at = changes?.commits.findIndex(entry => sameCommit(entry.commit, commit)) ?? -1
  const left = changes === undefined || at === -1 ? null : at < changes.commits.length - 1 || changes.uncommitted.length > 0
  return (
    <p className="flex max-w-2xl items-start gap-2 text-sm">
      <CircleAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
      <span>{t(left === null ? 'later' : left ? 'laterSomething' : 'laterNothing')}</span>
    </p>
  )
}
