// One job: a project's or an agent's conversations: the pinned ones, then the rest, then the ones put away.

import { tr } from '@/i18n'
import { cn } from 'cn'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { Archive, ArchiveRestore, ChevronRight, Ellipsis, MessageSquare, Pin, PinOff, Trash2 } from 'lucide-react'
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
import { NavFold } from './nav-item'
import { navRow } from './nav-row'
import { markThread, useThreadMarks } from './thread-marks'

/** What the open conversation is doing, beside its own row; its own slot, apart from the role icon and the arrow. */
function RowActivity({ projectId, threadId }: { projectId: string; threadId: string }) {
  const state = useRowActivity(projectId, threadId)
  return state === null || state === 'idle' ? null : <ActivityMark state={state} size={14} mode="still" />
}

export function ThreadList({ projectId, selected, profile, filter = '', limit }: {
  projectId: string; selected?: string; profile?: string; filter?: string
  /** Shows this many until the person asks for all. */
  limit?: number
}) {
  const { data: threads, isPending } = useQuery(profile === undefined ? threadsQuery(projectId) : agentThreadsQuery(profile))
  const { data: catalog } = useQuery({
    ...conversationRolesQuery(projectId),
    enabled: profile === undefined && threads?.some(thread => thread.agent_role != null) === true,
  })
  const marks = useThreadMarks()
  const [deleting, setDeleting] = useState<PlanningThread | null>(null)
  const [open, setOpen] = useState(false)
  const [expanded, setExpanded] = useState<Record<string, boolean>>({})
  const [all, setAll] = useState(false)

  if (isPending) return <SkeletonContent label={tr('shell.loadingConversations')} className="px-2" />

  const ids = new Set(threads?.map(thread => thread.id))
  const childrenOf = (thread: PlanningThread) => threads?.filter(child => child.design_parent_thread_id === thread.id) ?? []
  const q = filter.trim().toLowerCase()
  const matches = (thread: PlanningThread) => q === '' || thread.title.toLowerCase().includes(q)
  const roots = threads?.filter(thread => (!thread.design_parent_thread_id || !ids.has(thread.design_parent_thread_id)) &&
    (matches(thread) || childrenOf(thread).some(matches))) ?? []
  const pinned = roots.filter(thread => marks.pinned.includes(thread.id))
  const archived = roots.filter(thread => marks.archived.includes(thread.id))
  const rest = roots.filter(thread => !pinned.includes(thread) && !archived.includes(thread))
  const shown = limit === undefined || all || q !== '' ? rest : rest.filter((thread, index) => index < limit || thread.id === selected)

  function renderThread(thread: PlanningThread, nested = false) {
    const children = nested ? [] : childrenOf(thread)
    const isSelected = thread.id === selected
    const showChildren = expanded[thread.id] ?? children.some(child => child.id === selected)
    const role = profile === undefined && thread.agent_role != null
      ? roleAppearance(catalog, thread.agent_role)
      : null
    const mark = marks.pinned.includes(thread.id) ? 'pinned' : marks.archived.includes(thread.id) ? 'archived' : null
    return (
      <li key={thread.id}>
        <div className="group/thread relative flex items-center">
          <Link
            to="/projects/$projectId/threads/$threadId"
            params={{ projectId, threadId: thread.id }}
            aria-current={isSelected ? 'page' : undefined}
            aria-label={role ? `${thread.title} · ${role.label}` : undefined}
            title={thread.title}
            className={cn(navRow(isSelected), children.length > 0 ? 'pe-14' : 'pe-8')}
          >
            {role ? <RoleIcon {...role} /> : <MessageSquare aria-hidden className="size-4 shrink-0" />}
            <span dir="auto" className="min-w-0 flex-1 truncate text-lead">
              {thread.title}
            </span>
            {isSelected && <RowActivity projectId={projectId} threadId={thread.id} />}
          </Link>
          <div className="absolute end-1 flex items-center">
            {children.length > 0 && (
              <Button size="icon-xs" variant="ghost" aria-label={tr('shell.designConversationsFor', { thread: thread.title })} aria-expanded={showChildren}
                onClick={() => setExpanded(current => ({ ...current, [thread.id]: !showChildren }))}>
                <ChevronRight className={cn('transition-transform', showChildren && 'rotate-90')} aria-hidden />
              </Button>
            )}
            <DropdownMenu>
              <DropdownMenuTrigger render={
                <Button variant="ghost" size="icon-xs"
                  className="opacity-0 transition-opacity group-hover/thread:opacity-100 focus-visible:opacity-100 aria-expanded:opacity-100 pointer-coarse:opacity-100"
                  aria-label={tr('shell.conversationOptions', { thread: thread.title })} />
              }>
                <Ellipsis />
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end">
                <DropdownMenuItem onClick={() => markThread(thread.id, mark === 'pinned' ? null : 'pinned')}>
                  {mark === 'pinned' ? <><PinOff /> {tr('shell.unpin')}</> : <><Pin /> {tr('shell.pin')}</>}
                </DropdownMenuItem>
                <DropdownMenuItem onClick={() => markThread(thread.id, mark === 'archived' ? null : 'archived')}>
                  {mark === 'archived' ? <><ArchiveRestore /> {tr('shell.takeOutOfTheArchive')}</> : <><Archive /> {tr('shell.archive')}</>}
                </DropdownMenuItem>
                <DropdownMenuItem onClick={() => { setDeleting(thread); setOpen(true) }}>
                  <Trash2 /> {tr('shell.delete2')}
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          </div>
        </div>
        {showChildren && children.length > 0 && (
          <ul className="ms-[15px] space-y-px border-s border-sidebar-border/80 ps-1.5">
            {children.map(child => renderThread(child, true))}
          </ul>
        )}
      </li>
    )
  }

  return (
    <>
      {pinned.length > 0 && <>
        <p className="flex items-center gap-1.5 px-2 pt-1 pb-0.5 text-2xs text-faint-foreground"><Pin aria-hidden className="size-3" />{tr('shell.pinned')}</p>
        <ul className="mb-1.5 space-y-px">{pinned.map(thread => renderThread(thread))}</ul>
      </>}
      <ul className="space-y-px">{shown.map(thread => renderThread(thread))}</ul>
      {shown.length < rest.length && <button type="button" onClick={() => setAll(true)} className={cn(navRow(), 'text-xs text-faint-foreground')}>
        {tr('shell.showAll', { count: rest.length })}
      </button>}
      {q !== '' && roots.length === 0 && <p className="px-2 py-1 text-xs text-faint-foreground">{tr('shell.noMatchingConversations')}</p>}
      {archived.length > 0 && <NavFold quiet label={tr('shell.archived')} count={archived.length} open={archived.some(thread => thread.id === selected)}>
        <ul className="space-y-px">{archived.map(thread => renderThread(thread))}</ul>
      </NavFold>}
      {deleting !== null && (
        <DeleteThreadDialog key={deleting.id} thread={deleting} open={open}
          onOpenChange={setOpen} isCurrent={selected === deleting.id} />
      )}
    </>
  )
}
