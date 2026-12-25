// One job: a permission request as a row that leads to that very request.
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { ChevronRight, ShieldQuestion } from 'lucide-react'
import { groupsQuery } from '@/api/groups'
import type { WaitingPermission } from '@/api/permissions'
import { threadQuery } from '@/api/threads'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { homeMessages } from '../home-messages'
import { useAgo } from './ago'
import { ownLine, rowClass } from './section'

export function PermissionRow({ request }: { request: WaitingPermission }) {
  const t = useMessages(homeMessages)
  const ago = useAgo()
  // The request names its conversation only; the conversation names its project.
  const thread = useQuery(threadQuery(request.thread_id))
  // A group member's conversation has no page a person writes in: its requests are answered on the group's.
  const group = useQuery(groupsQuery).data?.find(item => item.members.some(member => member.thread_id === request.thread_id))
  const said = (
    <>
      <ShieldQuestion aria-hidden className="size-4 shrink-0 text-warning" />
      <span className="min-w-0 flex-1">
        <span dir="auto" className={ownLine}>{request.title}</span>
        <span className="flex min-w-0 gap-1 overflow-hidden text-xs whitespace-nowrap text-muted-foreground">
          <span className="shrink-0"><bdi>{request.agent}</bdi> {t('asksPermission')}</span>
          {(group !== undefined || thread.data !== undefined) && <>{' · '}<bdi className="min-w-0 truncate">{group?.name ?? thread.data?.title}</bdi></>}
          <span className="shrink-0">{' · '}<bdi>{ago(request.asked_at)}</bdi></span>
        </span>
      </span>
      <span className="shrink-0 text-xs font-medium text-accent-line max-sm:hidden">{t('answer')}</span>
      <ChevronRight aria-hidden className="size-4 shrink-0 text-faint-foreground rtl:-scale-x-100" />
    </>
  )
  if (group !== undefined) {
    return <li><Link to="/aylul/groups/$groupId" params={{ groupId: group.id }} hash={`permission-${request.request_id}`} className={rowClass}>{said}</Link></li>
  }
  if (thread.data === undefined) {
    return (
      <li>
        <div aria-busy={thread.isPending} className={rowClass}>{said}</div>
        {thread.error !== null && <div className="px-4 pb-3"><ErrorLine error={thread.error} onRetry={() => void thread.refetch()} /></div>}
      </li>
    )
  }
  return (
    <li>
      <Link to="/projects/$projectId/threads/$threadId" params={{ projectId: thread.data.project_id, threadId: request.thread_id }}
        hash={`permission-${request.request_id}`} className={rowClass}>{said}</Link>
    </li>
  )
}
