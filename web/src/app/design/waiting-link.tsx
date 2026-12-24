import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { waitingQuery, type WaitingItem } from '@/api/design'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { designMessages } from '../design-messages'

export function WaitingLink({ projectId, kind }: {
  projectId: string
  kind: Exclude<WaitingItem['kind'], 'decision'>
}) {
  const t = useMessages(designMessages)
  const waiting = useQuery(waitingQuery(projectId))
  const count = waiting.data?.items.filter(item => item.kind === kind).length ?? 0
  if (waiting.error) return <ErrorLine error={waiting.error} />
  if (count === 0) return null
  return <Link to="/projects/$projectId/waiting" params={{ projectId }}
    className="mb-3 inline-block text-sm font-medium underline underline-offset-4">
    {t('waitingCount', { count })} <span aria-hidden>→</span>
  </Link>
}
