import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { waitingQuery, type WaitingItem } from '@/api/design'
import { ErrorLine } from '../error-line'

export function WaitingLink({ projectId, kind }: {
  projectId: string
  kind: Exclude<WaitingItem['kind'], 'decision'>
}) {
  const waiting = useQuery(waitingQuery(projectId))
  const count = waiting.data?.items.filter(item => item.kind === kind).length ?? 0
  if (waiting.error) return <ErrorLine error={waiting.error} />
  if (count === 0) return null
  return <Link to="/projects/$projectId/waiting" params={{ projectId }}
    className="mb-3 inline-block text-sm font-medium underline underline-offset-4">
    {count} waiting for you <span aria-hidden>→</span>
  </Link>
}
