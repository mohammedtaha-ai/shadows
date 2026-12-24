// One job: one project's or agent's conversations in the sidebar.

import { cn } from 'cn'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { ChevronRight, Ellipsis, MessageSquare, Pin, PinOff, Trash2 } from 'lucide-react'
import { useState } from 'react'
import type { PlanningThread } from '@/api/threads'
import { threadsQuery } from '@/api/threads'
import { agentThreadsQuery } from '@/api/aylul-profiles'
import { conversationRolesQuery, roleAppearance } from '@/api/conversation-roles'
import { ActivityMark } from '@/app/activity-mark'
import { useRowActivity } from '@/app/activity-presence'
import { RoleIcon } from '@/app/role-icon'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import {
  DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { useMessages } from '@/i18n'
import { DeleteThreadDialog } from './delete-thread-dialog'
import { sidebarMessages } from './messages'
import { usePinnedThreads } from './pinned-threads'
import { listRow } from './row-style'

/** What the open conversation is doing, beside its own row; its own slot, apart from the role icon and the arrow. */
function RowActivity({ projectId, threadId }: { projectId: string; threadId: string }) {
  const state = useRowActivity(projectId, threadId)
  return state === null || state === 'idle' ? null : <ActivityMark state={state} size={14} mode="still" />
}

export function ThreadList({ projectId, selected, profile, show = 'unpinned', match = '' }: {
  projectId: string
  selected?: string
  profile?: string
  /** A pinned conversation shows in the Pinned group and leaves its own list. */
  show?: 'pinned' | 'unpinned'
  /** The sidebar's search, lower case: only the titles that hold it, side by side. */
  match?: string
}) {
  const t = useMessages(sidebarMessages)
  const { data: threads, isPending } = useQuery(profile === undefined ? threadsQuery(projectId) : agentThreadsQuery(profile))
  const { data: catalog } = useQuery({
    ...conversationRolesQuery(projectId),
    enabled: profile === undefined && threads?.some(thread => thread.agent_role != null) === true,
  })
  const { isPinned, togglePin } = usePinnedThreads()
  const [deleting, setDeleting] = useState<PlanningThread | null>(null)
  const [open, setOpen] = useState(false)
  const [expanded, setExpanded] = useState<Record<string, boolean>>({})

  if (isPending) return show === 'pinned' ? null : <SkeletonContent label={t('loadThreads')} className="my-2 w-auto px-2.5" />

  const ids = new Set(threads?.map(thread => thread.id))
  const roots = match !== ''
    ? threads?.filter(thread => thread.title.toLowerCase().includes(match))
    : threads?.filter(thread => (!thread.design_parent_thread_id || !ids.has(thread.design_parent_thread_id)) &&
      isPinned(thread.id) === (show === 'pinned'))

  function renderThread(thread: PlanningThread, children: PlanningThread[] | null) {
    const isSelected = thread.id === selected
    const showChildren = expanded[thread.id] ?? children?.some(child => child.id === selected) ?? false
    const pinned = isPinned(thread.id)
    const role = profile === undefined && thread.agent_role != null
      ? roleAppearance(catalog, thread.agent_role)
      : null
    return (
      <li key={thread.id}>
        <div className="group/thread relative flex items-center">
          {children !== null && children.length > 0 && (
            <Button
              size="icon-xs"
              variant="ghost"
              className="shrink-0"
              aria-label={t('designThreads', { name: thread.title })}
              aria-expanded={showChildren}
              onClick={() => setExpanded(current => ({ ...current, [thread.id]: !showChildren }))}
            >
              <ChevronRight className={cn('size-3.5', showChildren ? 'rotate-90' : 'rtl:-scale-x-100')} aria-hidden />
            </Button>
          )}
          <Link
            to="/projects/$projectId/threads/$threadId"
            params={{ projectId, threadId: thread.id }}
            aria-current={isSelected ? 'page' : undefined}
            aria-label={role ? `${thread.title} · ${role.label}` : undefined}
            className={cn(listRow(isSelected), 'group-hover/thread:pe-8 group-focus-within/thread:pe-8 pointer-coarse:pe-8')}
          >
            {role ? <RoleIcon {...role} /> : show === 'pinned' && <MessageSquare aria-hidden className="size-4" />}
            <span dir="auto" className="min-w-0 flex-1 truncate text-start">
              {thread.title}
            </span>
            {isSelected && <RowActivity projectId={projectId} threadId={thread.id} />}
          </Link>
          <DropdownMenu>
            <DropdownMenuTrigger render={
              <Button
                variant="ghost"
                size="icon-xs"
                className="absolute end-1 opacity-0 transition-opacity group-hover/thread:opacity-100 focus-visible:opacity-100 data-popup-open:opacity-100 pointer-coarse:opacity-100"
                aria-label={t('threadOptions', { name: thread.title })}
              />
            }>
              <Ellipsis className="size-3.5" />
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              {/* A design conversation stays with its parent, so it has no pin of its own. */}
              {children !== null && (
                <DropdownMenuItem onClick={() => togglePin({ project: projectId, thread: thread.id, ...(profile === undefined ? {} : { profile }) })}>
                  {pinned ? <PinOff aria-hidden /> : <Pin aria-hidden />} {pinned ? t('unpin') : t('pin')}
                </DropdownMenuItem>
              )}
              <DropdownMenuItem onClick={() => { setDeleting(thread); setOpen(true) }}>
                <Trash2 aria-hidden /> {t('delete')}
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
        {showChildren && children !== null && children.length > 0 && (
          <ul className="ms-6 space-y-0.5">
            {children.map(child => renderThread(child, null))}
          </ul>
        )}
      </li>
    )
  }

  return (
    <>
      <ul className="space-y-0.5">
        {roots?.map(thread => renderThread(thread, match !== '' ? [] : threads?.filter(child => child.design_parent_thread_id === thread.id) ?? []))}
      </ul>
      {deleting !== null && (
        <DeleteThreadDialog key={deleting.id} thread={deleting} open={open}
          onOpenChange={setOpen} isCurrent={selected === deleting.id} />
      )}
    </>
  )
}
