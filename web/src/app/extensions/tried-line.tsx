// One job: the words for what trying an item here gave, the same on its row, on its page and on an add-on.
import { cn } from 'cn'
import type { NotRun, Tried } from '@/api/item-trials'
import { useMessages } from '@/i18n'
import { useMoment } from '../moment'
import { trialMessages } from './trial-messages'

const WORDS = { passed: 'passed', failed: 'failed', could_not_run: 'couldNotRun', earlier_version: 'earlier' } as const
const LOOK = { passed: 'text-success', failed: 'text-destructive-foreground', could_not_run: 'text-warning', earlier_version: 'text-muted-foreground' } as const

/** An item with no answer says only that: it is not a worse one. */
export function TriedLine({ tried }: { tried: Tried | null | undefined }) {
  const t = useMessages(trialMessages)
  const moment = useMoment()
  if (tried == null) return <p className="text-xs text-muted-foreground">{t('notTried')}</p>
  return (
    <p className={cn('text-xs', LOOK[tried.state])}>
      {t(WORDS[tried.state], { at: moment(tried.at) })}
      {tried.reason != null && <span className="text-muted-foreground"> · <Why reason={tried.reason} /></span>}
    </p>
  )
}

function Why({ reason }: { reason: NotRun }) {
  const t = useMessages(trialMessages)
  switch (reason.why) {
    case 'no_program': return t('noProgram', { program: `\u2068${reason.program}\u2069` })
    case 'timed_out': return t('timedOut', { seconds: reason.seconds })
    case 'not_started': return t('notStarted', { error: `\u2068${reason.error}\u2069` })
    case 'stopped': return t('stopped')
  }
}
