// Approval attribution with a link to the request's own conversation.
import { Rich, tr } from '@/i18n'
import { Link } from '@tanstack/react-router'
import { useQuery } from '@tanstack/react-query'
import { connectionsQuery } from '@/api/external-connections'
import type { Plan } from '@/api/workflows'

export function ApprovedBy({ by, projectId, connectionId }: {
  by: Plan['approved_by'] | null | undefined
  projectId: string
  connectionId?: string | null
}) {
  if (by == null) return null
  if (by.agent === 'human') return <span>{tr('design.approvedByYou')}</span>
  if (by.agent.startsWith('external:')) return <ExternalApproval connectionId={connectionId} />
  return <span>{tr('design.approvedByThePlannerAtYourRequest')}
    {by.request && <> · <Link to="/projects/$projectId/threads/$threadId"
      params={{ projectId, threadId: by.request.thread_id }}
      hash={`entry-${by.request.ordinal}`}>{tr('design.yourMessage')}</Link></>}
  </span>
}

function ExternalApproval({ connectionId }: { connectionId?: string | null }) {
  const connections = useQuery({ ...connectionsQuery, enabled: connectionId != null })
  const name = connections.data?.find(connection => connection.id === connectionId)?.name
  return <span><Rich text="design.approvedThrough" values={{ name: name ?? tr('design.anExternalAgent') }} parts={{ name: <bdi /> }} /></span>
}
