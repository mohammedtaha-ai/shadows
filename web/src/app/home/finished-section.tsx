// One job: the runs that ended lately and that no other list of the page tells of.
import { useMessages } from '@/i18n'
import { homeMessages } from '../home-messages'
import { ReadLine } from '../read-line'
import { type Day, useFinishedRuns } from './feed'
import { FinishedRow } from './rows'
import { Rows, Section } from './section'

/** For the page to draw once its day is known, so a run is never first here and then in another list. */
export function FinishedSection({ day, projectId }: { day: Day | undefined; projectId?: string }) {
  const t = useMessages(homeMessages)
  const { reads, finished } = useFinishedRuns(day, projectId)
  if (finished.length === 0 && reads.every(read => read.data !== undefined && read.error === null)) return null
  return (
    <Section title={t('finishedLately')}>
      <ReadLine read={reads} reading={t('finishedReading')} unread={t('finishedUnread')} />
      {finished.length > 0 && <Rows>{finished.slice(0, 5).map(of => <FinishedRow key={of.run.id} of={of} named={projectId === undefined} />)}</Rows>}
    </Section>
  )
}
