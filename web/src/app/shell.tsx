// One job: the two-pane frame every screen sits in.

import { Outlet, useParams } from '@tanstack/react-router'
import { useEffect, useRef } from 'react'
import { AnimatePresence, MotionConfig } from 'motion/react'
import { useProjectEvents } from '@/stream'
import { ActivityPresenceProvider } from '@/app/activity-presence'
import { useSettingsShortcut } from '@/app/navigation'
import { NewProjectProvider } from '@/app/new-project'
import { Sidebar, SidebarToggle, useSidebarState } from '@/app/sidebar'
import { SettingsDialog } from '@/app/settings'
import { PersonTheme } from '@/app/settings'
import { SettingsDraftProvider } from '@/app/project-settings'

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
  return (
    // `user`: with `prefers-reduced-motion`, Motion keeps fades and drops
    // every movement.
    <MotionConfig reducedMotion="user">
      <NewProjectProvider>
        <ActivityPresenceProvider>
        <PersonTheme />
        <div className="flex h-dvh overflow-hidden">
          <AnimatePresence initial={false}>{sidebar.shown && <Sidebar key="sidebar" narrow={sidebar.narrow} onToggle={sidebar.toggle} onHide={sidebar.hide} />}</AnimatePresence>
          {/* While the sidebar is hidden its button floats over the page's start corner. A page
              whose heading stands there marks it `data-sidebar-toggle-space`, and it makes room. */}
          <main className={`relative flex min-w-0 flex-1 flex-col ${!sidebar.shown ? '[&_[data-sidebar-toggle-space]]:ps-13 max-md:[&>div>header]:ps-13 [&>div>div>header]:ps-13 [&_[data-conversation-header]]:ps-13' : ''}`}>
            {!sidebar.shown && <SidebarToggle shown={false} onToggle={sidebar.toggle} className="absolute top-2 start-2.5 z-20" />}
            <SettingsDraftProvider><Outlet /></SettingsDraftProvider>
          </main>
        </div>
        <SettingsDialog />
        </ActivityPresenceProvider>
      </NewProjectProvider>
    </MotionConfig>
  )
}
