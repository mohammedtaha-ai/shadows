import { SkeletonContent } from '@/components/ui/skeleton'
import { useQueries, useQuery, useQueryClient } from '@tanstack/react-query'
import { useLocation, useParams } from '@tanstack/react-router'
import { useEffect, useRef } from 'react'
import { agentsQuery } from '@/api/aylul-profiles'
import { groupMessagesQuery, groupQuery, type Group } from '@/api/groups'
import { operationsQuery, type Operation } from '@/api/threads'
import { waitingPermissionsQuery, type WaitingPermission } from '@/api/permissions'
import { colorOf } from '@/app/agents'
import { initialTurnState, PermissionAnswer, runningTurn, turnReducer } from '@/app/conversation'
import { holdThreadRefresh, useProjectEvents } from '@/stream'
import { ErrorLine } from '../error-line'
import { ReadLine } from '../read-line'
import { GroupComposer } from './group-composer'
import { GroupLog } from './group-log'
import { useMessages } from '@/i18n'
import { groupsMessages } from './messages'

export function GroupPage() {
  const t = useMessages(groupsMessages)
  const { groupId } = useParams({ from: '/aylul/groups/$groupId' })
  const group = useQuery(groupQuery(groupId))
  const unread = group.error && <ErrorLine error={group.error} onRetry={() => void group.refetch()} />
  if (!group.data) return unread ? <div className="p-6">{unread}</div>
    : <SkeletonContent label={t('groupLoading')} layout="conversation" className="p-6" />
  // A failed refresh leaves the open group, with whatever is being written in it, where it is.
  return <>{unread && <div className="px-5 pt-3">{unread}</div>}<OpenGroup key={groupId} group={group.data} /></>
}

/** A member thinks while its thread has a turn that has not ended, by the conversation's one rule. */
function running(operations: readonly Operation[] | undefined) {
  const snapshot = { type: 'snapshot', operations: operations ?? [], now: 0 } as const
  return runningTurn(turnReducer(initialTurnState, snapshot)) !== null
}

function OpenGroup({ group }: { group: Group }) {
  const t = useMessages(groupsMessages)
  const agents = useQuery(agentsQuery)
  const log = useQuery(groupMessagesQuery(group.id))
  const permissions = useQuery(waitingPermissionsQuery)
  const client = useQueryClient()
  const projectId = agents.data?.project_id
  const operations = useQueries({ queries: group.members.map(member => operationsQuery(member.thread_id)) })
  useProjectEvents(projectId)
  const members = group.members
  // Each group refetch makes new member objects; the holds follow the thread ids only.
  const threadIds = JSON.stringify(members.map(member => member.thread_id))
  useEffect(() => {
    const release = (JSON.parse(threadIds) as string[]).map(threadId => holdThreadRefresh(client, threadId, { projectId }))
    return () => release.forEach(stop => stop())
  }, [client, threadIds, projectId])
  const live = agents.data?.agents.filter(agent => !agent.deleted) ?? []
  const colors = new Map(live.map(agent => [agent.slug, colorOf(agent.character_color).swatch]))
  const mentionable = members.filter(member => colors.has(member.slug))
  const thinking = members.filter((_member, index) => running(operations[index].data))
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <header className="border-b border-border px-5 py-4">
        <h1 dir="auto" className="text-lg font-semibold">{group.name}</h1>
        {group.needs_you && <p className="text-sm text-warning">{t('needsYou')}</p>}
        {thinking.map(member => <p key={member.slug} role="status" className="text-sm text-muted-foreground">{t('isThinking', { name: member.name })}</p>)}
        <ReadLine narrow read={[agents, ...operations]} unread={t('membersUnread')} />
      </header>
      {log.error && <div className="px-5 pt-3"><ErrorLine error={log.error} onRetry={() => void log.refetch()} /></div>}
      {log.isPending && <SkeletonContent label={t('messagesLoading')} className="px-5 pt-3" />}
      <GroupLog messages={log.data ?? []} colors={colors} />
      {permissions.error
        ? <div className="px-4"><ErrorLine error={permissions.error} onRetry={permissions.isFetching ? undefined : () => void permissions.refetch()} /></div>
        : <section aria-label={t('permissionRequests')} className="max-h-[35%] space-y-2 overflow-y-auto px-4">
          {permissions.data?.map(request => {
            const member = members.find(value => value.thread_id === request.thread_id)
            if (!member) return null
            return <MemberRequest key={JSON.stringify([request.thread_id, request.request_id])} name={member.name} request={request} />
          })}
        </section>}
      <GroupComposer groupId={group.id} members={mentionable} />
    </div>
  )
}

/** One member's request; a link that names it brings it into view with the keyboard on it, unless
 * the person already put the keyboard elsewhere. */
function MemberRequest({ name, request }: { name: string; request: WaitingPermission }) {
  const card = useRef<HTMLElement>(null)
  const linked = useLocation().hash.replace(/^#/, '') === `permission-${request.request_id}`
  useEffect(() => {
    if (!linked) return
    card.current?.scrollIntoView({ block: 'nearest' })
    if (document.activeElement === document.body) card.current?.focus({ preventScroll: true })
  }, [linked])
  return (
    <article ref={card} tabIndex={-1} className="space-y-2 rounded-xl border border-warning/30 p-3 outline-none focus:ring-2 focus:ring-ring/60">
      <h2 dir="auto" className="text-sm font-semibold">{name}</h2>
      <p dir="auto" className="whitespace-pre-wrap text-sm">{request.title}</p>
      <PermissionAnswer request={request} />
    </article>
  )
}
