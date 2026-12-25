// One job: one project's or agent's conversations in the sidebar, the ones put away folded under them.

import { cn } from 'cn'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { Archive, ArchiveRestore, ChevronRight, Ellipsis, MessageSquare, Pin, PinOff, Trash2 } from 'lucide-react'
import { type ReactNode, useState } from 'react'
import type { PlanningThread } from '@/api/threads'
import { threadsQuery } from '@/api/threads'
import { agentThreadsQuery } from '@/api/aylul-profiles'
import { conversationRolesQuery, roleAppearance } from '@/api/conversation-roles'
import { ActivityMark } from '@/app/activity-mark'
import { isResult } from '@/app/activity-motion'
import { useRowActivity } from '@/app/activity-presence'
import { dayAt, StandingMark, useMarkName, useStanding } from '@/app/home'
import { ReadLine } from '@/app/read-line'
import { RoleIcon } from '@/app/role-icon'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import {
  DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { useMessages } from '@/i18n'
import { useArchivedThreads } from './archived-threads'
import { DeleteThreadDialog } from './delete-thread-dialog'
import { sidebarMessages } from './messages'
import { NavFold } from './nav-item'
import { usePinnedThreads, usePlacedPins } from './pinned-threads'
import { listRow } from './row-style'
import { useSettingNames } from '@/app/setting-names'

/** A long list shows this many until the person asks for the rest. */
const SHOWN = 12

/** What the open conversation is doing, beside its own row; its own slot, apart from the role icon and the arrow.
 * While it does nothing, how it stands; a turn that ended says nothing over what still `waits` for the person. */
function RowActivity({ projectId, threadId, waits, children }: { projectId: string; threadId: string; waits: boolean; children: ReactNode }) {
  const state = useRowActivity(projectId, threadId)
  return state === null || state === 'idle' || (waits && isResult(state)) ? children : <ActivityMark state={state} size={14} mode="still" />
}

/** A row that changes group is drawn anew there, so the focus its menu gives back would land nowhere:
    it goes to the row, or, while that is folded away, to the button that shows it. */
function followRow(thread: string, projectId: string, profile?: string) {
  const list = CSS.escape(profile ?? projectId)
  const section = profile === undefined ? `project-${list}-section` : `agent-${list}-section`
  requestAnimationFrame(() => {
    for (const place of [`[data-thread-row="${CSS.escape(thread)}"]`, `[data-put-away="${list}"] button`, `[aria-controls="${section}"]`]) {
      const found = document.querySelector<HTMLElement>(`#app-sidebar ${place}`)
      if (found !== null) { found.focus(); return }
    }
  })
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
  const names = useSettingNames()
  const t = useMessages(sidebarMessages)
  const list = useQuery(profile === undefined ? threadsQuery(projectId) : agentThreadsQuery(profile))
  const { data: threads, isPending } = list
  const { data: catalog } = useQuery({
    ...conversationRolesQuery(projectId),
    enabled: profile === undefined && threads?.some(thread => thread.agent_role != null) === true,
  })
  const { day } = useStanding(projectId)
  const markName = useMarkName()
  /** How these conversations stand. A task's run is told on its task, not on the conversation it runs in. */
  const standingOf = (ids: readonly string[]) =>
    day && dayAt(day, at => at.task === null && at.thread_id !== null && ids.includes(at.thread_id))
  usePlacedPins(projectId, profile, threads)
  const { isPinned, togglePin } = usePinnedThreads()
  const { isArchived, archive, restore } = useArchivedThreads()
  const [all, setAll] = useState(false)
  const [deleting, setDeleting] = useState<PlanningThread | null>(null)
  const [open, setOpen] = useState(false)
  const [expanded, setExpanded] = useState<Record<string, boolean>>({})

  if (isPending) return show === 'pinned' ? null : <SkeletonContent label={t('loadThreads')} className="my-2 w-auto px-2.5" />

  const ids = new Set(threads?.map(thread => thread.id))
  const roots = match !== ''
    ? threads?.filter(thread => thread.title.toLowerCase().includes(match))
    : threads?.filter(thread => (!thread.design_parent_thread_id || !ids.has(thread.design_parent_thread_id)) &&
      isPinned(thread.id) === (show === 'pinned'))

  const archived = match !== '' || show === 'pinned' ? [] : roots?.filter(thread => isArchived(thread.id)) ?? []
  const rest = roots?.filter(thread => !archived.includes(thread)) ?? []
  const childrenOf = (thread: PlanningThread) => match !== '' ? [] : threads?.filter(child => child.design_parent_thread_id === thread.id) ?? []
  /** What waits or stopped is never one of those a long list leaves out. */
  const calls = (thread: PlanningThread) => {
    const stands = standingOf([thread.id, ...childrenOf(thread).map(child => child.id)])
    return stands !== undefined && (stands.waiting.length > 0 || stands.stopped.length > 0)
  }
  const shown = match !== '' || all ? rest : rest.filter((thread, index) => index < SHOWN || thread.id === selected || calls(thread))

  function renderThread(thread: PlanningThread, children: PlanningThread[] | null) {
    const isSelected = thread.id === selected
    const showChildren = expanded[thread.id] ?? children?.some(child => child.id === selected) ?? false
    const pinned = isPinned(thread.id)
    const away = isArchived(thread.id)
    const pin = () => togglePin({ project: projectId, thread: thread.id, ...(profile === undefined ? {} : { profile }) })
    const look = profile === undefined && thread.agent_role != null
      ? roleAppearance(catalog, thread.agent_role)
      : null
    const role = look && { ...look, label: names.name('role', look.role, look.label) }
    // Folded away, a design conversation is told on the row that holds it.
    const stands = standingOf([thread.id, ...showChildren || children === null ? [] : children.map(child => child.id)])
    const mark = stands && <StandingMark of={stands} />
    const said = stands === undefined ? null : markName(stands)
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
            aria-label={role ? [thread.title, role.label, ...said === null ? [] : [said]].join(' · ') : undefined}
            title={thread.title}
            data-thread-row={thread.id}
            className={cn(listRow(isSelected), 'group-hover/thread:pe-8 group-focus-within/thread:pe-8 pointer-coarse:pe-8')}
          >
            {role ? <RoleIcon {...role} /> : show === 'pinned' && <MessageSquare aria-hidden className="size-4" />}
            {/* As wide as its words, so a title in the other language stays beside its icon. */}
            <span dir="auto" className="min-w-0 truncate">
              {thread.title}
            </span>
            <span className="ms-auto flex shrink-0 empty:hidden">
              {isSelected
                ? <RowActivity projectId={projectId} threadId={thread.id} waits={stands !== undefined && stands.waiting.length > 0}>{mark}</RowActivity>
                : mark}
            </span>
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
              {children !== null && <>
                <DropdownMenuItem onClick={() => { restore(thread.id); pin(); followRow(thread.id, projectId, profile) }}>
                  {pinned ? <PinOff aria-hidden /> : <Pin aria-hidden />} {pinned ? t('unpin') : t('pin')}
                </DropdownMenuItem>
                {/* Pinned or put away, never both. */}
                <DropdownMenuItem onClick={() => {
                  if (away) restore(thread.id)
                  else { if (pinned) pin(); archive(thread.id) }
                  followRow(thread.id, projectId, profile)
                }}>
                  {away ? <ArchiveRestore aria-hidden /> : <Archive aria-hidden />} {away ? t('unarchive') : t('archive')}
                </DropdownMenuItem>
              </>}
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
      {/* The Pinned group says it once for all its lists. */}
      {show === 'unpinned' && <ReadLine read={list} unread={t('threadsUnread')} narrow className="px-2.5 py-1.5" />}
      <ul className="space-y-0.5">
        {shown.map(thread => renderThread(thread, childrenOf(thread)))}
      </ul>
      {shown.length < rest.length && (
        <button type="button" onClick={() => setAll(true)} className={cn(listRow(false), 'text-xs text-muted-foreground')}>
          {t('showAll', { count: rest.length })}
        </button>
      )}
      {archived.length > 0 && (
        <div data-put-away={profile ?? projectId}><NavFold label={t('archivedThreads')} count={archived.length} open={archived.some(thread => thread.id === selected)}>
          <ul className="space-y-0.5">{archived.map(thread => renderThread(thread, childrenOf(thread)))}</ul>
        </NavFold></div>
      )}
      {deleting !== null && (
        <DeleteThreadDialog key={deleting.id} thread={deleting} open={open}
          onOpenChange={setOpen} isCurrent={selected === deleting.id} />
      )}
    </>
  )
}
