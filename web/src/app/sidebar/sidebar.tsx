// One job: the pane beside the rail: a heading, a filter, and the list of the part that is open.

import { tr } from '@/i18n'
import { isRtl } from '@/i18n/language'
import { cn } from 'cn'
import { motion, useReducedMotion } from 'motion/react'
import { useRef, useState } from 'react'
import { useParams } from '@tanstack/react-router'
import { Plus, Search, X } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { useOpenNewProject } from '@/app/new-project'
import { useOpenSettings } from '@/app/navigation'
import type { Area } from '@/app/shell/area'
import { Rail } from '@/app/shell/rail'
import { AgentList } from './agent-list'
import { CapabilitiesNav } from './capabilities-nav'
import { GroupList } from './group-list'
import { ProjectList } from './project-list'
import { ProjectNav, ProjectNavFoot } from './project-nav'
import { ProjectSwitcher } from './project-switcher'
import { SidebarToggle } from './sidebar-toggle'

const WIDTH = 272

export function Sidebar({ area, narrow, onToggle, onHide }: { area: Area; narrow: boolean; onToggle: () => void; onHide: () => void }) {
  const reducedMotion = useReducedMotion()
  const openNewProject = useOpenNewProject()
  const openSettings = useOpenSettings()
  const { projectId } = useParams({ strict: false })
  const inProject = area === 'projects' ? projectId : undefined
  const shown = area === 'aylul' ? 'aylul' : area === 'capabilities' ? 'capabilities' : inProject !== undefined ? 'project' : 'projects'
  const { heading, filterText, navLabel } = WORDS[shown]
  // Display only: the lists narrow what the client already holds.
  const [filter, setFilter] = useState('')
  const [searchOpen, setSearchOpen] = useState(false)
  const searchInputRef = useRef<HTMLInputElement | null>(null)
  const closeSearch = () => { setSearchOpen(false); setFilter('') }
  const toggleSearch = () => {
    if (searchOpen) closeSearch()
    else { setSearchOpen(true); requestAnimationFrame(() => searchInputRef.current?.focus()) }
  }
  return (
    <>
    {narrow && (
      <motion.button
        type="button"
        aria-label={tr('shell.closeSidebar')}
        className="fixed inset-0 z-30 bg-background/70 backdrop-blur-xs"
        initial={{ opacity: 0 }}
        animate={{ opacity: 1 }}
        exit={{ opacity: 0 }}
        transition={{ duration: reducedMotion ? 0 : 0.2, ease: 'easeOut' }}
        onClick={() => {
          onHide()
          requestAnimationFrame(() => document.querySelector<HTMLButtonElement>('main [data-sidebar-toggle]')?.focus())
        }}
      />
    )}
    <motion.aside
      id="app-sidebar"
      className={cn(
        'flex shrink-0 overflow-hidden border-e border-sidebar-border/70 bg-sidebar text-sidebar-foreground',
        narrow && 'fixed inset-y-0 start-0 z-40 max-w-[90vw] shadow-2xl',
      )}
      style={narrow ? { width: WIDTH + 56 } : undefined}
      initial={narrow ? { x: isRtl() ? '100%' : '-100%' } : { width: 0 }}
      animate={narrow ? { x: 0 } : { width: WIDTH }}
      exit={narrow ? { x: isRtl() ? '100%' : '-100%' } : { width: 0 }}
      transition={{ duration: reducedMotion ? 0 : 0.18, ease: 'easeOut' }}
    >
      {narrow && <Rail area={area} />}
      <div className="flex min-w-0 flex-1 flex-col" style={narrow ? undefined : { width: WIDTH }}>
      <header className="flex h-12 shrink-0 items-center gap-0.5 px-2">
        {inProject !== undefined ? <ProjectSwitcher projectId={inProject} />
          : <p className="min-w-0 flex-1 truncate px-2 text-sm font-semibold">{heading}</p>}
        <Tooltip>
          <TooltipTrigger render={
            <Button variant="ghost" size="icon-sm" aria-label={tr('shell.searchSidebar')} aria-expanded={searchOpen} onClick={toggleSearch}
              className={cn('text-muted-foreground', (searchOpen || filter !== '') && 'bg-accent text-accent-foreground')}>
              <Search aria-hidden />
            </Button>
          } />
          <TooltipContent>{searchOpen ? tr('shell.closeFilter') : filterText}</TooltipContent>
        </Tooltip>
        {(shown === 'aylul' || shown === 'projects') && (
          <Button variant="ghost" size="icon-sm" className="text-muted-foreground" aria-label={shown === 'aylul' ? tr('shell.newAgent') : tr('shell.newProject')} title={shown === 'aylul' ? tr('shell.newAgent') : tr('shell.newProject')}
            onClick={() => shown === 'aylul' ? openSettings('agents', 'new') : openNewProject()}>
            <Plus aria-hidden />
          </Button>
        )}
        <SidebarToggle shown onToggle={onToggle} />
      </header>
      {searchOpen && (
        <div className="relative mx-2 mb-1.5 flex items-center">
          <Search aria-hidden className="pointer-events-none absolute start-2.5 size-3.5 text-faint-foreground" />
          <input
            ref={searchInputRef}
            type="search"
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
            onKeyDown={(e) => { if (e.key === 'Escape') { e.stopPropagation(); closeSearch() } }}
            placeholder={`${filterText}…`}
            aria-label={tr('shell.filterSidebar')}
            className="h-8 w-full rounded-lg border border-sidebar-border bg-input-background pe-7 ps-8 text-xs text-sidebar-foreground outline-none placeholder:text-faint-foreground focus:border-accent-line/70"
          />
          <button
            type="button"
            aria-label={tr('shell.clearSidebarFilter')}
            onClick={() => { if (filter !== '') { setFilter(''); searchInputRef.current?.focus() } else setSearchOpen(false) }}
            className="absolute end-2 rounded p-0.5 text-faint-foreground hover:text-sidebar-foreground"
          >
            <X aria-hidden className="size-3" />
          </button>
        </div>
      )}
      <nav aria-label={navLabel} className="min-h-0 flex-1 overflow-y-auto px-2 pt-1 pb-3">
        {shown === 'aylul' ? <><GroupList filter={filter} /><AgentList filter={filter} /></>
          : shown === 'capabilities' ? <CapabilitiesNav filter={filter} />
          : inProject !== undefined ? <ProjectNav key={inProject} projectId={inProject} filter={filter} />
          : <ProjectList filter={filter} />}
      </nav>
      {inProject !== undefined && <div className="border-t border-sidebar-border/60 p-2"><ProjectNavFoot projectId={inProject} /></div>}
      </div>
    </motion.aside>
    </>
  )
}

const WORDS = {
  projects: { heading: tr('shell.projects'), filterText: tr('shell.filterProjects'), navLabel: tr('shell.projectsAndConversations') },
  project: { heading: '', filterText: tr('shell.filterConversations'), navLabel: tr('shell.projectNav') },
  aylul: { heading: tr('shell.aylul'), filterText: tr('shell.filterAgents'), navLabel: tr('shell.groupsAgentsAndConversations') },
  capabilities: { heading: tr('shell.capabilities'), filterText: tr('shell.filterProjects'), navLabel: tr('shell.capabilities') },
} as const
