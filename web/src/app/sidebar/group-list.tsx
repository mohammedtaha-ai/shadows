import { useMessages } from '@/i18n'
import { sidebarMessages } from './messages'
import { useQuery } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import { Plus } from 'lucide-react'
import { useState } from 'react'
import { agentsQuery } from '@/api/aylul-profiles'
import { groupsQuery } from '@/api/groups'
import { ColorDot } from '@/app/agents'
import { NewGroupDialog } from '@/app/groups'
import { Button } from '@/components/ui/button'
import { useProjectEvents } from '@/stream'
import { dayAt, markOf, StandingMark, useStanding } from '../home'
import { ReadLine } from '../read-line'
import { TASK_STATE_LOOK } from '../task-state'
import { LookIcon } from '../task-state-mark'
import { listRow } from './row-style'
import { SkeletonContent } from '@/components/ui/skeleton'

export function GroupList({ filter }: { filter: string }) {
  const t = useMessages(sidebarMessages)
  const agents = useQuery(agentsQuery)
  const groups = useQuery({ ...groupsQuery, enabled: agents.isSuccess })
  const [open, setOpen] = useState(false)
  const navigate = useNavigate()
  useProjectEvents(agents.data?.project_id)
  const { day } = useStanding(agents.data?.project_id)
  const list = groups.data?.filter(group => group.name.toLowerCase().includes(filter.trim().toLowerCase()))
  const live = agents.data?.agents.filter(agent => !agent.deleted) ?? []
  return (
    <section aria-label={t('agentGroups')} className="space-y-0.5">
      <div className="flex h-7 items-center justify-between ps-2.5 pe-1">
        <h2 className="text-[0.8125rem] font-medium text-muted-foreground">{t('groups')}</h2>
        <Button type="button" size="icon-xs" variant="ghost" aria-label={t('newGroup')} title={t('newGroup')}
          disabled={live.length === 0} onClick={() => setOpen(true)}><Plus aria-hidden className="size-4" /></Button>
      </div>
      {/* The groups are asked for only once the agents are known, so an unread agent list hides them too. */}
      <ReadLine read={agents.data === undefined ? agents : groups} unread={t('groupsUnread')} narrow className="px-2.5 py-1.5" />
      {(agents.isPending || (agents.isSuccess && groups.isPending)) && <SkeletonContent label={t('loadGroups')} className="px-2.5" />}
      {list?.map(group => {
        const stands = day && dayAt(day, at => at.group_id === group.id)
        const waits = stands !== undefined && markOf(stands) === 'needs'
        return <Link key={group.id} to="/aylul/groups/$groupId" params={{ groupId: group.id }}
          className={listRow(false)} activeProps={{ 'aria-current': 'page', className: listRow(true) }}>
          <span dir="auto" className="min-w-0 truncate">{group.name}</span>
          <span className="ms-auto flex shrink-0 items-center gap-2">
            {group.members.map(member => {
              const agent = live.find(item => item.slug === member.slug)
              return agent ? <ColorDot key={member.slug} id={agent.character_color} />
                : <span key={member.slug} aria-hidden className="size-2.5 rounded-full bg-muted-foreground" />
            })}
          </span>
          {/* A member's word to the person is the group's own to tell: the reading of the projects holds only what stops or asks. */}
          {group.needs_you && !waits ? <LookIcon look={TASK_STATE_LOOK.handed_back} name={t('needsYou')} /> : stands && <StandingMark of={stands} />}
        </Link>
      })}
      {open && <NewGroupDialog agents={live} onClose={() => setOpen(false)} onCreated={groupId => {
        setOpen(false)
        void navigate({ to: '/aylul/groups/$groupId', params: { groupId } })
      }} />}
    </section>
  )
}
