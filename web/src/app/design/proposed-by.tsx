// Who proposed a waiting item: the Planner, linked to its card in the conversation, or the
// external connection that proposed it.
import { Link } from '@tanstack/react-router'
import { useQuery } from '@tanstack/react-query'
import type { WaitingItem } from '@/api/design'
import { connectionsQuery } from '@/api/external-connections'
import { threadsQuery } from '@/api/threads'
import { useMessages } from '@/i18n'
import { designMessages } from '../design-messages'

export function ProposedBy({ item, projectId }: { item: WaitingItem; projectId: string }) {
  const t = useMessages(designMessages)
  return <p className="text-sm text-muted-foreground">{t('from')} {item.thread_id
    ? <PlannerSource threadId={item.thread_id} ordinal={item.entry_ordinal} projectId={projectId} />
    : <bdi><ConnectionName connectionId={item.connection_id} /></bdi>}</p>
}

function PlannerSource({ threadId, ordinal, projectId }: {
  threadId: string
  ordinal: number | null
  projectId: string
}) {
  const t = useMessages(designMessages)
  const threads = useQuery(threadsQuery(projectId))
  const title = threads.data?.find(thread => thread.id === threadId)?.title
  return <>{t('thePlanner')} · <Link to="/projects/$projectId/threads/$threadId"
    params={{ projectId, threadId }} hash={ordinal == null ? undefined : `entry-${ordinal}`}>
    <bdi>{title ?? t('anotherConversation')}</bdi></Link></>
}

/** The external connection's name, or a plain stand-in while it loads or once it is gone. */
export function ConnectionName({ connectionId }: { connectionId: string | null | undefined }) {
  const t = useMessages(designMessages)
  const connections = useQuery({ ...connectionsQuery, enabled: connectionId != null })
  return <>{connections.data?.find(connection => connection.id === connectionId)?.name ?? t('anExternalAgent')}</>
}
