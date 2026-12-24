import { ChevronDown, PanelRight } from 'lucide-react'
import type { ReactNode, Ref } from 'react'
import type { RoleAppearance } from '@/api/conversation-roles'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { useMessages } from '@/i18n'
import { RoleIcon } from '../role-icon'
import { conversationMessages } from './conversation-messages'

export function ConversationHeader({
  title, role, details, status, controls, dockOpen, onToggleDock, dockButtonRef,
}: {
  title: string
  role?: RoleAppearance
  details: ReactNode
  status: ReactNode
  controls: ReactNode
  dockOpen: boolean
  onToggleDock?: () => void
  dockButtonRef?: Ref<HTMLButtonElement>
}) {
  const t = useMessages(conversationMessages)
  const heading = role ? `${title} · ${role.label}` : title
  const icon = role && <RoleIcon {...role} size={20} />
  return (
    <header data-conversation-header className="flex min-h-12 shrink-0 items-center justify-between gap-2 border-b border-border bg-background/80 px-3 py-1.5 sm:px-4">
      {onToggleDock ? <Popover>
        <h1 aria-label={heading} className="min-w-0">
          <PopoverTrigger
            aria-label={t('conversationDetails')}
            className="flex max-w-full items-center gap-1.5 rounded-md px-2 py-1.5 text-sm font-medium hover:bg-muted"
          >
            {icon}
            <bdi className="truncate">{title}</bdi>
            <ChevronDown aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
          </PopoverTrigger>
        </h1>
        <PopoverContent keepMounted align="start" aria-label={t('conversationDetails')} className="space-y-2"
          render={(props, state) => <div {...props} role={state.open ? 'dialog' : undefined} />}
        >
          {details}
        </PopoverContent>
      </Popover> : (
        <div className="min-w-0">
          <h1 aria-label={role ? heading : undefined} className="flex items-center gap-1.5 text-sm font-medium">
            {icon}<bdi className="truncate">{title}</bdi>
          </h1>
          {details}
        </div>
      )}
      <div className="flex min-w-0 items-center justify-end gap-2">
        {controls}
        {status}
        {onToggleDock && (
          <Tooltip>
            <TooltipTrigger render={
              <button ref={dockButtonRef} type="button" aria-label={t('sidePanel')} aria-expanded={dockOpen}
                onClick={onToggleDock}
                className="grid size-8 shrink-0 place-items-center rounded-md border border-border hover:bg-muted aria-expanded:bg-accent/20"
              >
                <PanelRight className="size-4" aria-hidden />
              </button>
            } />
            <TooltipContent side="bottom">{t('sidePanel')}</TooltipContent>
          </Tooltip>
        )}
      </div>
    </header>
  )
}
