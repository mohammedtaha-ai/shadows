// One job: an open project's pages, plans and executor runs beside its conversations.

import { cn } from 'cn'
import { Link, useLocation } from '@tanstack/react-router'
import { Blocks, ChevronRight, Clock, Layers, LayoutDashboard, type LucideIcon, Orbit, PencilRuler, RotateCw, Route, Settings } from 'lucide-react'
import { useState } from 'react'
import { NeedsMark } from '@/app/home'
import { projectMessages } from '@/app/project/messages'
import { PAGE_GROUPS, pageAt } from '@/app/project/pages'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { ExecutorList } from './executor-list'
import { sidebarMessages } from './messages'
import { NavFold } from './nav-item'
import { listRow } from './row-style'
import { WorkflowList } from './workflow-list'

const GROUP_ICONS: Record<'design' | 'plan', LucideIcon> = { design: PencilRuler, plan: Route }

/** One project's queue as far as it was read: only without `pending` and `error` does 0 mean nothing waits. */
export interface Waiting {
  readonly count: number
  readonly pending: boolean
  readonly error: Error | null
  readonly retry: () => void
}

export function ProjectTools({ projectId, waiting, workflow, startOpen }: {
  projectId: string
  waiting: Waiting
  workflow?: string
  /** The URL's project starts with its tools open; the others stay a list of conversations. */
  startOpen: boolean
}) {
  const t = useMessages(sidebarMessages)
  const page = useMessages(projectMessages)
  const { pathname, search } = useLocation()
  const { view, section } = search as { view?: string; section?: string }
  // Only the project whose page is open has one of its pages lit.
  const here = pathname.startsWith(`/projects/${projectId}/`) ? pageAt(pathname, view) : undefined
  const onSettings = pathname === `/projects/${projectId}/settings`
  const onEnvironment = onSettings && section === 'environment'
  const [open, setOpen] = useState(startOpen)
  const sectionId = `project-${projectId}-tools`
  return (
    <div className="mt-0.5">
      <button
        type="button"
        aria-expanded={open}
        aria-controls={sectionId}
        onClick={() => setOpen(!open)}
        className={cn(listRow(false), 'text-muted-foreground')}
      >
        <span>{t('projectTools')}</span>
        <ChevronRight aria-hidden className={cn('size-3.5 transition-transform duration-150 motion-reduce:transition-none', open ? 'rotate-90' : 'rtl:-scale-x-100')} />
      </button>
      <div id={sectionId} role="group" aria-label={t('projectTools')} className="space-y-0.5 ps-2">
        {open && (
          <>
            <Link to="/projects/$projectId" params={{ projectId }} activeOptions={{ exact: true, includeSearch: false }}
              className={listRow(false)} activeProps={{ 'aria-current': 'page', className: listRow(true) }}>
              <LayoutDashboard aria-hidden className="size-4 text-muted-foreground" />
              {t('overview')}
            </Link>
            <Link to="/projects/$projectId/galaxy" params={{ projectId }} className={listRow(false)} activeProps={{ 'aria-current': 'page', className: listRow(true) }}>
              <Orbit aria-hidden className="size-4 text-muted-foreground" />
              {t('galaxy')}
            </Link>
            {waiting.count === 0 && waiting.error === null && <WaitingLink projectId={projectId} waiting={waiting} />}
            {PAGE_GROUPS.map(group => (
              <NavFold key={group.id} label={page(group.label)} icon={GROUP_ICONS[group.id]} open={here?.group.id === group.id}>
                <ul className="space-y-0.5">
                  {group.pages.map(entry => (
                    <li key={entry.id}>
                      <Link to={entry.address.to} params={{ projectId }} search={entry.address.search as never}
                        aria-current={here?.page.id === entry.id ? 'page' : undefined} className={listRow(here?.page.id === entry.id)}>
                        {page(entry.label)}
                      </Link>
                    </li>
                  ))}
                </ul>
              </NavFold>
            ))}
            <WorkflowList projectId={projectId} selected={workflow} />
            <ExecutorList projectId={projectId} />
            <Link to="/projects/$projectId/workspace" params={{ projectId }} className={listRow(false)} activeProps={{ 'aria-current': 'page', className: listRow(true) }}>
              <Layers aria-hidden className="size-4 text-muted-foreground" />
              {t('workspace')}
            </Link>
            <Link to="/projects/$projectId/settings" params={{ projectId }} search={{ section: 'environment' }} className={listRow(onEnvironment)}
              aria-current={onEnvironment ? 'page' : undefined}>
              <Blocks aria-hidden className="size-4 text-muted-foreground" />
              {t('environment')}
            </Link>
            <Link to="/projects/$projectId/settings" params={{ projectId }} className={listRow(onSettings && !onEnvironment)}
              aria-current={onSettings && !onEnvironment ? 'page' : undefined}>
              <Settings aria-hidden className="size-4 text-muted-foreground" />
              {t('projectSettings')}
            </Link>
          </>
        )}
      </div>
    </div>
  )
}

/** What waits for an answer in one project; its count shows while there is any. A queue that
 * could not be read says so on its row, with the way to read it again beside it. */
export function WaitingLink({ projectId, waiting }: { projectId: string; waiting: Waiting }) {
  const t = useMessages(sidebarMessages)
  const { count, pending, error, retry } = waiting
  return (
    <div className="flex items-center">
      <Link to="/projects/$projectId/waiting" params={{ projectId }} className={listRow(false)} activeProps={{ 'aria-current': 'page', className: listRow(true) }}>
        <Clock aria-hidden className="size-4 text-muted-foreground" />
        {t('waitingForYou')}
        {pending || error !== null ? <NeedsMark count={count} pending={pending} error={error} />
          : count > 0 && <span className="ms-auto rounded-full bg-warning/15 px-1.5 text-xs text-warning">{count}</span>}
      </Link>
      {error !== null && (
        <Button size="icon-xs" variant="ghost" className="shrink-0" aria-label={t('retryWaiting')} title={t('retryWaiting')} onClick={retry}>
          <RotateCw aria-hidden className="size-3.5" />
        </Button>
      )}
    </div>
  )
}
