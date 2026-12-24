// One job: the button that hides or shows the sidebar.

import { PanelLeft } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { useMessages } from '@/i18n'
import { sidebarMessages } from './messages'

export function SidebarToggle({ shown, onToggle, className }: { shown: boolean; onToggle: () => void; className?: string }) {
  const t = useMessages(sidebarMessages)
  const label = shown ? t('hideSidebar') : t('showSidebar')
  return <Tooltip><TooltipTrigger render={<Button variant="ghost" size="icon-sm" className={className} aria-label={label} aria-expanded={shown} aria-controls="app-sidebar" onClick={onToggle}><PanelLeft aria-hidden className="rtl:-scale-x-100" /></Button>} /><TooltipContent side="bottom">{label} (Ctrl+B)</TooltipContent></Tooltip>
}
