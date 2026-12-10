import { ChevronDown, PanelRight } from 'lucide-react'
import type { ReactNode, Ref } from 'react'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'

export function ConversationHeader({
  title, details, status, controls, dockOpen, onToggleDock, dockButtonRef,
}: {
  title: string
  details: ReactNode
  status: ReactNode
  controls: ReactNode
  dockOpen: boolean
  onToggleDock?: () => void
  dockButtonRef?: Ref<HTMLButtonElement>
}) {
  return (
    <header data-conversation-header className="flex min-h-12 shrink-0 items-center justify-between gap-2 border-b border-border bg-background/80 px-3 py-1.5 sm:px-4">
      {onToggleDock ? <Popover>
        <h1 aria-label={title} className="min-w-0">
          <PopoverTrigger
            aria-label="Conversation details"
            className="flex max-w-full items-center gap-1.5 rounded-md px-2 py-1.5 text-sm font-medium hover:bg-muted"
          >
            <bdi className="truncate">{title}</bdi>
            <ChevronDown aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
          </PopoverTrigger>
        </h1>
        <PopoverContent keepMounted align="start" aria-label="Conversation details" className="space-y-2"
          render={(props, state) => <div {...props} role={state.open ? 'dialog' : undefined} />}
        >
          {details}
        </PopoverContent>
      </Popover> : (
        <div className="min-w-0">
          <h1 dir="auto" className="truncate text-sm font-medium">{title}</h1>
          {details}
        </div>
      )}
      <div className="flex min-w-0 items-center justify-end gap-2">
        {controls}
        {status}
        {onToggleDock && (
          <Tooltip>
            <TooltipTrigger render={
              <button ref={dockButtonRef} type="button" aria-label="Side panel" aria-expanded={dockOpen}
                onClick={onToggleDock}
                className="grid size-8 shrink-0 place-items-center rounded-md border border-border hover:bg-muted aria-expanded:bg-accent/20"
              >
                <PanelRight className="size-4" aria-hidden />
              </button>
            } />
            <TooltipContent side="bottom">Side panel</TooltipContent>
          </Tooltip>
        )}
      </div>
    </header>
  )
}
