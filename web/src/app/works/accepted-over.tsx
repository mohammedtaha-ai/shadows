// One job: the person's own word over checks that did not pass, said of the work for good.

import { CircleAlert } from 'lucide-react'
import type { AcceptedOver } from '@/api/works'
import { useMessages } from '@/i18n'
import { useMoment } from '../moment'
import { heldMessages } from './held-messages'
import { PathList } from './name-list'
import { reviewMessages } from './review-messages'

export function AcceptedOverNote({ over }: { over: AcceptedOver }) {
  const t = useMessages(reviewMessages)
  const words = useMessages(heldMessages)
  const moment = useMoment()
  return (
    <div className="flex items-start gap-2 rounded-lg border border-warning/40 bg-warning/10 p-3 text-sm">
      <CircleAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
      <div className="min-w-0 space-y-1.5">
        <p>{t('acceptedOver', { when: moment(over.at) })}</p>
        <PathList label={words('checksLabel')} paths={over.checks} />
        <p>{t('acceptedReason')} <bdi>{over.reason}</bdi></p>
      </div>
    </div>
  )
}
