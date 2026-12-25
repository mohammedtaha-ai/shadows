// One job: what a reading of the projects is worth: under way, failed, in part, old, or all clear.
import { Check, CircleAlert } from 'lucide-react'
import { Fragment } from 'react'
import { useMessages } from '@/i18n'
import { homeMessages } from '../home-messages'
import { ReadLine } from '../read-line'
import { sharedMessages } from '../shared-messages'
import { useClock } from './ago'
import { projectName, type useStanding } from './feed'
import { useStandingWords } from './standing-words'

/** Only a whole reading that needs no look is called clear, and only with its time. A project's own page
 * never says it: there it would pass for every project's. */
export function StandingLine({ standing: { read, day }, on }: { standing: ReturnType<typeof useStanding>; on: 'start' | 'today' | 'project' }) {
  const t = useMessages(homeMessages)
  const retry = useMessages(sharedMessages)('retry')
  const words = useStandingWords()
  const clock = useClock()
  const time = read.data === undefined ? '' : clock(read.data.read_at * 1000)
  const failed = read.error !== null
  return (
    <div className="space-y-1.5 text-xs text-muted-foreground empty:hidden">
      <ReadLine read={read} reading={t('dayReading')} unread={t('dayUnread')} narrow={on === 'start'} />
      {day !== undefined && day.unread.length > 0 && (
        <p role="status" className="flex items-start gap-1.5">
          <CircleAlert aria-hidden className="mt-px size-3.5 shrink-0 text-warning" />
          <span>
            {t('partsUnread')}{' '}
            {day.unread.map(({ part, projects }, index) => (
              <Fragment key={part}>
                {index > 0 && t('comma')}{words.part(part)}
                {projects.length > 0 && <> ({projects.map((project, at) => <Fragment key={project.project_id}>{at > 0 && t('comma')}<bdi>{projectName(project)}</bdi></Fragment>)})</>}
              </Fragment>
            ))}
          </span>
          <button type="button" onClick={() => void read.refetch({ cancelRefetch: false })} disabled={read.isFetching}
            className="shrink-0 rounded-sm text-foreground underline underline-offset-2 outline-none hover:no-underline focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-60">
            {retry}
          </button>
        </p>
      )}
      {!failed && on !== 'project' && day?.clear === true && (
        <p role="status" className="flex items-start gap-1.5">
          <Check aria-hidden className="mt-px size-3.5 shrink-0 text-success" />
          <span>{day.olderStopped > 0 ? t('clearOlder', { time, n: day.olderStopped }) : t('clear', { time })}</span>
        </p>
      )}
      {!failed && on === 'today' && day?.clear === false && <p>{t('asOf', { time })}</p>}
    </div>
  )
}
