// One job: what a running turn is busy with, beside its mark: the tool still open, how long it has worked.

import { useEffect, useState } from 'react'
import { useMessages } from '@/i18n'
import { activityMessages } from './activity-messages'
import type { ToolStep } from './activity-rows'
import { stepLine } from './activity-text'
import { duration } from './subagent-text'

export function TurnProgress({ since, step, waiting = false }: {
  /** When the turn began, once Core has listed it. */
  since: string | undefined
  /** The newest tool call that has not ended. */
  step: ToolStep | undefined
  /** The agent asked for a permission: nothing runs until the person answers. */
  waiting?: boolean
}) {
  const say = useMessages(activityMessages)
  const [now, setNow] = useState(() => Date.now())
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000)
    return () => clearInterval(timer)
  }, [])
  const worked = since === undefined ? Number.NaN : now - Date.parse(since)
  if (waiting) return <p className="min-w-0 truncate ps-2.5 text-xs font-medium text-warning">{say('statusWaiting')}</p>
  return (
    // A timer is read when the reader comes to it, and never announced as it counts.
    <p className="flex min-w-0 items-center gap-2 ps-2.5 text-xs text-muted-foreground">
      {step !== undefined && <span dir="auto" className="truncate font-medium text-foreground">{stepLine(step, say, true).text}</span>}
      {!Number.isNaN(worked) && <span role="timer" className="shrink-0 tabular-nums">{say('workingFor', { time: duration(Math.max(0, worked), say) })}</span>}
    </p>
  )
}
