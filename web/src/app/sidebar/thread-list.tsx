import { useMessages } from '@/i18n'
import { sidebarMessages } from './messages'
// One job: an open project's conversations in the sidebar.

import { cn } from 'cn'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { ChevronRight, Ellipsis, MessageSquare, Trash2 } from 'lucide-react'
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
import { DeleteThreadDialog } from './delete-thread-dialog'

/** What the open conversation is doing, beside its own row; its own slot, apart from the role icon and the arrow. */
function RowActivity({ projectId, threadId }: { projectId: string; threadId: string }) {
  const state = useRowActivity(projectId, threadId)
  return state === null || state === 'idle' ? null : <ActivityMark state={state} size={14} mode="still" />
}

export function ThreadList({ projectId, selected, profile }: { projectId: string; selected?: string; profile?: string }) {
  const t = useMessages(sidebarMessages)
  const { data: threads, isPending } = useQuery(profile === undefined ? threadsQuery(projectId) : agentThreadsQuery(profile))
  const { data: catalog } = useQuery({
    ...conversationRolesQuery(projectId),
    enabled: profile === undefined && threads?.some(thread => thread.agent_role != null) === true,
  })
  const [deleting, setDeleting] = useState<PlanningThread | null>(null)
  const [open, setOpen] = useState(false)
  const [expanded, setExpanded] = useState<Record<string, boolean>>({})

  if (isPending) return <SkeletonContent label={t('loadThreads')} className="my-2 ms-4 w-auto ps-2" />

  const ids = new Set(threads?.map(thread => thread.id))
  const roots = threads?.filter(thread => !thread.design_parent_thread_id || !ids.has(thread.design_parent_thread_id))

  function renderThread(thread: PlanningThread, children: PlanningThread[] = []) {
    const isSelected = thread.id === selected
    const showChildren = expanded[thread.id] ?? children.some(child => child.id === selected)
    const role = profile === undefined && thread.agent_role != null
      ? roleAppearance(catalog, thread.agent_role)
      : null
    return (
      <li key={thread.id}>
        <div className="group/thread flex items-center gap-0.5">
          {children.length > 0 && (
            <Button
              size="icon"
              variant="ghost"
              className="size-6 shrink-0"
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
                className={cn(
                  'flex min-w-0 flex-1 items-center gap-2 rounded-e-lg border-s-2 px-2.5 py-1.5 text-xs transition-all focus-visible:outline focus-visible:outline-ring',
                  isSelected
                    ? 'border-accent-line bg-gradient-to-r from-accent/35 to-secondary/70 font-medium text-secondary-foreground'
                    : 'border-transparent text-muted-foreground hover:bg-sidebar-accent/70 hover:text-sidebar-foreground',
                )}
              >
                {role ? <RoleIcon {...role} /> : <MessageSquare aria-hidden className={cn('size-3.5 shrink-0', isSelected && 'text-accent-line')} />}
                <span dir="auto" className="min-w-0 flex-1 truncate text-start">
                  {thread.title}
                </span>
                {isSelected && <RowActivity projectId={projectId} threadId={thread.id} />}
              </Link>
              <DropdownMenu>
                <DropdownMenuTrigger render={
                  <Button
                    variant="ghost"
                    size="icon"
                    className="size-6 shrink-0 opacity-70 transition-opacity group-hover/thread:opacity-100"
                    aria-label={t('threadOptions', { name: thread.title })}
                  />
                }>
                  <Ellipsis className="size-3.5" />
                </DropdownMenuTrigger>
                <DropdownMenuContent align="end">
                  <DropdownMenuItem onClick={() => { setDeleting(thread); setOpen(true) }}>
                    <Trash2 /> {t('delete')}
                  </DropdownMenuItem>
                </DropdownMenuContent>
              </DropdownMenu>
        </div>
        {showChildren && children.length > 0 && (
          <ul className="ms-5 space-y-0.5 border-s border-sidebar-border/80 ps-2">
            {children.map(child => renderThread(child))}
          </ul>
        )}
      </li>
    )
  }

  return (
    <>
      <ul className="mt-1 mb-1.5 ms-4 space-y-0.5 border-s border-sidebar-border/80 ps-2">
        {roots?.map(thread => renderThread(thread, threads?.filter(child => child.design_parent_thread_id === thread.id)))}
      </ul>
      {deleting !== null && (
        <DeleteThreadDialog key={deleting.id} thread={deleting} open={open}
          onOpenChange={setOpen} isCurrent={selected === deleting.id} />
      )}
    </>
  )
}
