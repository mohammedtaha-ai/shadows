// One job: the bar over the sidebar — the workspace menu, hiding the pane,
// moving through history, and the workspace switch.

import { useRouter } from '@tanstack/react-router'
import { ChevronLeft, ChevronRight } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { sidebarMessages } from './messages'
import { SidebarToggle } from './sidebar-toggle'
import type { Workspace } from './workspace'
import { WorkspaceMenu, WorkspaceSwitch } from './workspace-switcher'

export function TitleBar({ workspace, onSwitch, onToggle }: {
  workspace: Workspace
  onSwitch: (next: Workspace) => void
  onToggle: () => void
}) {
  const t = useMessages(sidebarMessages)
  const { history } = useRouter()
  return (
    <header className="flex h-11.25 shrink-0 items-center gap-1 px-2.5">
      <WorkspaceMenu workspace={workspace} onSwitch={onSwitch} />
      <SidebarToggle shown onToggle={onToggle} />
      <Button variant="ghost" size="icon-sm" className="text-muted-foreground" aria-label={t('goBack')} title={t('goBack')} onClick={() => history.back()}>
        <ChevronLeft aria-hidden className="rtl:-scale-x-100" />
      </Button>
      <Button variant="ghost" size="icon-sm" className="text-muted-foreground" aria-label={t('goForward')} title={t('goForward')} onClick={() => history.forward()}>
        <ChevronRight aria-hidden className="rtl:-scale-x-100" />
      </Button>
      <span className="ms-auto"><WorkspaceSwitch workspace={workspace} onSwitch={onSwitch} /></span>
    </header>
  )
}
