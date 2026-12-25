// One job: the left pane — its bar, the main destinations, the workspace's
// conversations, whether the daemon answers, and the person's menu.

import { cn } from 'cn'
import { motion, useReducedMotion } from 'motion/react'
import { useState } from 'react'
import { useLocation, useParams } from '@tanstack/react-router'
import { DesktopSidebarActions } from '@/app/desktop'
import { FollowProjects, useStanding } from '@/app/home'
import { useLocale, useMessages } from '@/i18n'
import { ConnectionIndicator } from '../daemon-status'
import { ReadLine } from '../read-line'
import { AccountMenu } from './account-menu'
import { AgentList } from './agent-list'
import { CapabilitiesNav } from './capabilities-nav'
import { GroupList } from './group-list'
import { sidebarMessages } from './messages'
import { NavRows } from './nav-rows'
import { PinnedList } from './pinned-list'
import { ProjectList } from './project-list'
import { TitleBar } from './title-bar'
import { useWorkspace } from './workspace'

const WIDTH = 270

export function Sidebar({ narrow, onToggle, onHide }: { narrow: boolean; onToggle: () => void; onHide: () => void }) {
  const reducedMotion = useReducedMotion()
  const t = useMessages(sidebarMessages)
  const rtl = useLocale().direction === 'rtl'
  const hiddenX = rtl ? '100%' : '-100%'
  const { workspace, switchTo } = useWorkspace()
  const { projectId, threadId } = useParams({ strict: false })
  const { read } = useStanding()
  const onExtensions = useLocation().pathname.startsWith('/extensions')
  // Display only: the lists narrow to it. It belongs to the workspace it was typed in.
  const [search, setSearch] = useState({ workspace, text: '' })
  const filter = search.workspace === workspace ? search.text : ''
  return (
    <>
    {narrow && (
      <motion.button
        type="button"
        aria-label={t('closeSidebar')}
        className="fixed inset-0 z-30 bg-overlay"
        initial={{ opacity: 0 }}
        animate={{ opacity: 1 }}
        exit={{ opacity: 0 }}
        transition={{ duration: reducedMotion ? 0 : 0.2, ease: 'easeOut' }}
        onClick={() => {
          onHide()
          requestAnimationFrame(() => document.querySelector<HTMLButtonElement>('main button[aria-controls="app-sidebar"]')?.focus())
        }}
      />
    )}
    <motion.aside
      id="app-sidebar"
      className={cn(
        'relative flex shrink-0 flex-col overflow-hidden border-e border-sidebar-border bg-sidebar text-sidebar-foreground',
        narrow && 'fixed inset-y-0 start-0 z-40 max-w-[85vw] shadow-xl',
      )}
      style={narrow ? { width: WIDTH } : undefined}
      initial={narrow ? { x: hiddenX } : { width: 0 }}
      animate={narrow ? { x: 0 } : { width: WIDTH }}
      exit={narrow ? { x: hiddenX } : { width: 0 }}
      transition={{ duration: reducedMotion ? 0 : 0.2, ease: 'easeOut' }}
    >
      <TitleBar workspace={workspace} onSwitch={switchTo} onToggle={onToggle} />
      {/* The destinations stay put while the lists scroll; a short window scrolls both. */}
      <nav
        aria-label={workspace === 'aylul' ? t('navAgents') : t('navProjects')}
        className="flex min-h-0 flex-1 flex-col px-2 pt-2 [@media(max-height:32rem)]:block [@media(max-height:32rem)]:overflow-y-auto"
      >
        <NavRows key={workspace} workspace={workspace} filter={filter} onFilter={text => setSearch({ workspace, text })} onExtensions={() => { if (narrow) onHide() }} />
        <div className="-mx-2 mt-4 min-h-0 flex-1 space-y-3 overflow-y-auto px-2 pb-3">
          {/* Every mark below comes from this one reading, so its failure is said once, over them all. */}
          <FollowProjects />
          <ReadLine read={read} unread={t('standingUnread')} narrow className="px-2.5" />
          {onExtensions && <CapabilitiesNav filter={filter} />}
          {filter.trim() === '' && <PinnedList workspace={workspace} selected={threadId} />}
          {workspace === 'aylul'
            ? <><GroupList filter={filter} /><AgentList filter={filter} /></>
            : <ProjectList filter={filter} />}
        </div>
      </nav>
      <DesktopSidebarActions />
      <footer className="space-y-1 border-t border-sidebar-border p-2">
        <AccountMenu workspace={workspace} onSwitch={switchTo} />
        <div className="px-2 pb-1">
          <ConnectionIndicator projectId={projectId} />
        </div>
      </footer>
    </motion.aside>
    </>
  )
}
