// Who proposed a waiting item: the Planner, linked to its card in the conversation, or the
// external connection that proposed it.
import { Rich, tr } from '@/i18n'
import { Link } from '@tanstack/react-router'
import { useQuery } from '@tanstack/react-query'
import type { WaitingProposal } from '@/api/design'
import { connectionsQuery } from '@/api/external-connections'
import { threadsQuery } from '@/api/threads'

export function ProposedBy({ item, projectId }: { item: WaitingProposal; projectId: string }) {
  return <p className="text-sm text-muted-foreground">{tr('design.cardFrom')} {item.thread_id
    ? <PlannerSource threadId={item.thread_id} ordinal={item.entry_ordinal} projectId={projectId} />
    : <bdi><ConnectionName connectionId={item.connection_id} /></bdi>}</p>
}

function PlannerSource({ threadId, ordinal, projectId }: {
  threadId: string
  ordinal: number | null
  projectId: string
}) {
  const threads = useQuery(threadsQuery(projectId))
  const title = threads.data?.find(thread => thread.id === threadId)?.title
  return <><Rich text="design.thePlanner" parts={{ link: <Link to="/projects/$projectId/threads/$threadId"
    params={{ projectId, threadId }} hash={ordinal == null ? undefined : `entry-${ordinal}`}>
    <bdi>{title ?? tr('design.aConversation')}</bdi></Link> }} /></>
}

/** The external connection's name, or a plain stand-in while it loads or once it is gone. */
export function ConnectionName({ connectionId }: { connectionId: string | null | undefined }) {
  const connections = useQuery({ ...connectionsQuery, enabled: connectionId != null })
  return <>{connections.data?.find(connection => connection.id === connectionId)?.name ?? tr('design.anExternalAgent')}</>
}
