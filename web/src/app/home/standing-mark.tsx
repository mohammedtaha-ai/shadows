// One job: how something stands, as a small mark beside its name, with its words for a screen reader.
import { cn } from 'cn'
import { useMessages } from '@/i18n'
import { homeMessages } from '../home-messages'
import { TONE_CLASS } from '../task-state'
import { LookIcon } from '../task-state-mark'
import { type Marked, markOf, type useStanding } from './feed'
import { MARK_LOOK, useMarkName } from './standing-words'

/** The first of its states, in `markOf`'s order; nothing where nothing is going on. `worded` where there is room for the words;
 * `counted` where a single thing that waits is a number too. */
export function StandingMark({ of: day, worded = false, counted = false, className }: {
  of: Marked; worded?: boolean; counted?: boolean; className?: string
}) {
  const name = useMarkName()(day)
  const mark = markOf(day)
  if (mark === null || name === null) return null
  const look = MARK_LOOK[mark]
  if (worded) {
    return (
      <span data-standing={mark} className={cn('inline-flex items-center gap-1.5 text-xs', TONE_CLASS[look.tone].text, className)}>
        <LookIcon look={look} className="motion-safe:animate-none" />{name}
      </span>
    )
  }
  return (
    <span data-standing={mark} title={name} className={cn('inline-flex shrink-0 items-center gap-0.5 text-xs text-warning tabular-nums', className)}>
      {/* Still: a column of turning marks would draw the eye to what needs nothing. */}
      <LookIcon look={look} name={name} className="motion-safe:animate-none" />
      {mark === 'needs' && (counted || day.waiting.length > 1) && <span aria-hidden>{day.waiting.length}</span>}
    </span>
  )
}

/** The whole day beside the way to its page: its mark and the one count of what waits. It never passes an
 * unfinished or failed read off as nothing. */
export function DayMark({ standing: { read, day }, className }: { standing: ReturnType<typeof useStanding>; className?: string }) {
  const t = useMessages(homeMessages)
  const missing = read.error !== null ? t('dayUnread') : day !== undefined && day.unread.length > 0 ? t('partsMissing') : null
  return (
    <span className={cn('inline-flex shrink-0 items-center gap-1.5', className)}>
      {day !== undefined && markOf(day) !== 'unread' && <StandingMark of={day} counted />}
      {missing !== null && <span title={missing} className="inline-flex"><LookIcon look={MARK_LOOK.unread} name={missing} /></span>}
      {missing === null && day === undefined && <span role="img" aria-label={t('dayReading')} className="text-xs text-muted-foreground">…</span>}
    </span>
  )
}
