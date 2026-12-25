// One job: the frame every screen sits in: the sidebar, the page under one bar, and the side panel beside it.

import { Outlet, useLocation, useParams } from '@tanstack/react-router'
import { cn } from 'cn'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { AnimatePresence, MotionConfig } from 'motion/react'
import { useProjectEvents } from '@/stream'
import { ActivityPresenceProvider } from '@/app/activity-presence'
import { CommandPalette, CommandPaletteProvider } from '@/app/command-palette'
import { useSettingsShortcut } from '@/app/navigation'
import { NewProjectProvider } from '@/app/new-project'
import { News } from '@/app/news'
import { PanelDock, PanelsProvider, usePanels } from '@/app/panels'
import { ShortcutsProvider } from '@/app/shortcuts'
import { StopAllProvider } from '@/app/stop-all'
import { Sidebar, useCurrentProject, useSidebarState } from '@/app/sidebar'
import { SettingsDialog } from '@/app/settings'
import { PersonTheme } from '@/app/settings'
import { SettingsDraftProvider } from '@/app/project-settings'
import { SidebarShownContext } from './sidebar-context'
import { TopBar, TopBarProvider } from './top-bar'

/** Below this the page and a panel do not fit side by side. */
const TWO_PANES = 736

export function Shell() {
  const { projectId } = useParams({ strict: false })
  useProjectEvents(projectId)
  useSettingsShortcut()
  const sidebar = useSidebarState()
  const previous = useRef(sidebar.shown)
  useEffect(() => {
    if (!previous.current && sidebar.shown) document.querySelector<HTMLButtonElement>('#app-sidebar button[aria-controls="app-sidebar"]')?.focus()
    previous.current = sidebar.shown
  }, [sidebar.shown])
  const [body, width] = useWidth()
  // A new session at `/` runs on the project last worked in, so the panel and the search offer that one.
  const current = useCurrentProject()
  const onStart = useLocation().pathname === '/'
  const startProject = onStart ? current?.id : undefined
  return (
    // `user`: with `prefers-reduced-motion`, Motion keeps fades and drops
    // every movement.
    <MotionConfig reducedMotion="user">
      <NewProjectProvider>
        <CommandPaletteProvider>
        <ShortcutsProvider>
        <StopAllProvider>
        <ActivityPresenceProvider>
        <PanelsProvider narrow={width !== null && width < TWO_PANES} startProject={startProject}>
        <TopBarProvider>
        <SidebarShownContext.Provider value={sidebar.shown && !sidebar.narrow}>
        <PersonTheme />
        <News />
        <div className="flex h-dvh overflow-hidden">
          <AnimatePresence initial={false}>
            {sidebar.shown && <Sidebar key="sidebar" narrow={sidebar.narrow} onToggle={sidebar.toggle} onHide={sidebar.hide} />}
          </AnimatePresence>
          <div ref={body} data-shell-body className="flex min-w-0 flex-1">
            <Page sidebarShown={sidebar.shown} onShowSidebar={sidebar.toggle} />
            <PanelDock available={width} />
          </div>
        </div>
        <SettingsDialog />
        <CommandPalette startProject={startProject} />
        </SidebarShownContext.Provider>
        </TopBarProvider>
        </PanelsProvider>
        </ActivityPresenceProvider>
        </StopAllProvider>
        </ShortcutsProvider>
        </CommandPaletteProvider>
      </NewProjectProvider>
    </MotionConfig>
  )
}

/** The page stays alive under a panel that covers it, so a draft and a running reply are where they were. */
function Page({ sidebarShown, onShowSidebar }: { sidebarShown: boolean; onShowSidebar: () => void }) {
  const { narrow, layout } = usePanels()
  const covered = narrow && layout.open
  return (
    <main hidden={covered} className={cn('relative min-w-0 flex-1 flex-col', !covered && 'flex')}>
      <TopBar sidebarShown={sidebarShown} onShowSidebar={onShowSidebar} />
      <div className="flex min-h-0 flex-1 flex-col">
        <SettingsDraftProvider><Outlet /></SettingsDraftProvider>
      </div>
    </main>
  )
}

/** The width the page and the side panel share; null until it is measured. */
function useWidth() {
  const element = useRef<HTMLDivElement>(null)
  const [width, setWidth] = useState<number | null>(null)
  useLayoutEffect(() => {
    if (element.current === null) return
    const measured = element.current.getBoundingClientRect().width
    if (measured > 0) setWidth(Math.floor(measured))
    const observer = new ResizeObserver(entries => {
      const next = entries[0]?.contentRect.width
      if (next !== undefined && next > 0) setWidth(Math.floor(next))
    })
    observer.observe(element.current)
    return () => observer.disconnect()
  }, [])
  return [element, width] as const
}
