// Approval attribution with a link to the request's own conversation.
import { Link } from '@tanstack/react-router'
import { useQuery } from '@tanstack/react-query'
import { connectionsQuery } from '@/api/external-connections'
import type { Plan } from '@/api/workflows'
import { useMessages } from '@/i18n'
import { designMessages } from '../design-messages'

export function ApprovedBy({ by, projectId, connectionId }: {
  by: Plan['approved_by'] | null | undefined
  projectId: string
  connectionId?: string | null
}) {
  const t = useMessages(designMessages)
  if (by == null) return null
  if (by.agent === 'human') return <span>{t('approvedByYou')}</span>
  if (by.agent.startsWith('external:')) return <ExternalApproval connectionId={connectionId} />
  return <span>{t('approvedByPlanner')}
    {by.request && <> · <Link to="/projects/$projectId/threads/$threadId"
      params={{ projectId, threadId: by.request.thread_id }}
      hash={`entry-${by.request.ordinal}`}>{t('yourMessage')}</Link></>}
  </span>
}

function ExternalApproval({ connectionId }: { connectionId?: string | null }) {
  const t = useMessages(designMessages)
  const connections = useQuery({ ...connectionsQuery, enabled: connectionId != null })
  const name = connections.data?.find(connection => connection.id === connectionId)?.name
  return <span>{t('approvedThrough')} <bdi>{name ?? t('anExternalAgent')}</bdi></span>
}
