// One job: an open project's pages, plans and executor runs beside its conversations.

import { cn } from 'cn'
import { Link, useLocation } from '@tanstack/react-router'
import { Blocks, ChevronRight, Clock, Layers, LayoutDashboard, type LucideIcon, Orbit, PencilRuler, Route, Settings } from 'lucide-react'
import { useState } from 'react'
import { type Day, proposalsOf, StandingMark } from '@/app/home'
import { projectMessages } from '@/app/project/messages'
import { PAGE_GROUPS, pageAt } from '@/app/project/pages'
import { useMessages } from '@/i18n'
import { ExecutorList } from './executor-list'
import { sidebarMessages } from './messages'
import { NavFold } from './nav-item'
import { listRow } from './row-style'
import { WorkflowList } from './workflow-list'

const GROUP_ICONS: Record<'design' | 'plan', LucideIcon> = { design: PencilRuler, plan: Route }

export function ProjectTools({ projectId, proposals, workflow, startOpen }: {
  projectId: string
  /** The way to the proposals stands here, unless one waits: then it stands over the conversations. */
  proposals: boolean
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
            {proposals && <ProposalsLink projectId={projectId} />}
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

/** The proposals and decisions to answer; what else waits is told on its own conversation, plan or task. */
export function ProposalsLink({ projectId, day }: { projectId: string; day?: Day }) {
  const t = useMessages(sidebarMessages)
  return (
    <Link to="/projects/$projectId/waiting" params={{ projectId }} className={listRow(false)} activeProps={{ 'aria-current': 'page', className: listRow(true) }}>
      <Clock aria-hidden className="size-4 text-muted-foreground" />
      {t('proposals')}
      {day !== undefined && <StandingMark of={proposalsOf(day)} className="ms-auto" />}
    </Link>
  )
}
