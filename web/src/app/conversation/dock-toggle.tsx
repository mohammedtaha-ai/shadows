// One job: the button at the bar's end that opens the side panel.

import { PanelRight } from 'lucide-react'
import type { Ref } from 'react'
import { Button } from '@/components/ui/button'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { useMessages } from '@/i18n'
import { conversationMessages } from './conversation-messages'

export function DockToggle({ open, onToggle, buttonRef }: {
  open: boolean
  onToggle: () => void
  buttonRef?: Ref<HTMLButtonElement>
}) {
  const t = useMessages(conversationMessages)
  return (
    <Tooltip>
      <TooltipTrigger render={
        <Button ref={buttonRef} variant="ghost" size="icon-sm" aria-label={t('sidePanel')} aria-expanded={open} onClick={onToggle}>
          <PanelRight className="size-4.5 rtl:-scale-x-100" aria-hidden />
        </Button>
      } />
      <TooltipContent side="bottom">{t('sidePanel')}</TooltipContent>
    </Tooltip>
  )
}
