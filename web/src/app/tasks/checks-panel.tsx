import { useQuery } from '@tanstack/react-query'
import { attemptChecksQuery } from '@/api/runs'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useMessages } from '@/i18n'
import { CheckRow } from '../check-row'
import { ErrorLine } from '../error-line'
import { tasksMessages } from '../tasks-messages'
import { resultTone, useConfirmationWords } from './confirmation-words'

/** The executor's report and Shadows' confirmation stay separate, as Core records them. */
export function ChecksPanel({ attemptId, projectId }: { attemptId: string; projectId: string }) {
  const t = useMessages(tasksMessages)
  const words = useConfirmationWords()
  const query = useQuery(attemptChecksQuery(attemptId, projectId))
  const result = query.data
  const confirmed = result && words(result.confirmation)
  return <section aria-label={t('checksHeading')} className="space-y-2 border-t border-border pt-3">
    <h3 className="text-sm font-semibold">{t('checksHeading')}</h3>
    {confirmed === undefined ? query.error === null && <SkeletonContent label={t('checksLoading')} layout="detail" /> : <>
      <p role="status" className={`text-xs ${resultTone(confirmed)}`}>{confirmed.words}</p>
      {result!.checks.length > 0 && <ul className="space-y-2">{result!.checks.map((check) => (
        <CheckRow key={`${check.for_task}:${check.id}`} check={check} showHeadRange={result!.confirmation.head === null} />
      ))}</ul>}
    </>}
    {query.error !== null && <ErrorLine error={query.error} />}
  </section>
}
