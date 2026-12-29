// One job: the button that hides or shows the sidebar.

import { tr } from '@/i18n'
import { cn } from 'cn'
import { PanelLeft } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'

export function SidebarToggle({ shown, onToggle, className }: { shown: boolean; onToggle: () => void; className?: string }) {
  const label = shown ? tr('shell.hideSidebar') : tr('shell.showSidebar')
  return <Tooltip><TooltipTrigger render={<Button data-sidebar-toggle variant="ghost" size="icon-sm" className={cn('text-muted-foreground aria-expanded:bg-transparent aria-expanded:hover:bg-muted', className)} aria-label={label} aria-expanded={shown} aria-controls="app-sidebar" onClick={onToggle}><PanelLeft aria-hidden /></Button>} /><TooltipContent>{tr('shell.ctrlB', { label })}</TooltipContent></Tooltip>
}
