// One job: the mark of a tool call that has not begun, because the person has not allowed it yet.

import { Hand } from 'lucide-react'
import { useMessages } from '@/i18n'
import { activityMessages } from './activity-messages'

export function StepWaits() {
  const say = useMessages(activityMessages)
  return <Hand role="img" aria-label={say('statusWaiting')} className="mt-px size-3.5 shrink-0 text-warning" />
}
