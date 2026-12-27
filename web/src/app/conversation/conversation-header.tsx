// One job: the open conversation's name, state and controls, in the shell's bar.
import { tr } from '@/i18n'
import { ChevronDown } from 'lucide-react'
import type { ReactNode } from 'react'
import type { RoleAppearance } from '@/api/conversation-roles'
import { TopBarContent } from '@/app/shell/top-bar'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { RoleIcon } from '../role-icon'

export function ConversationHeader({ title, role, details, status, controls }: {
  title: string
  role?: RoleAppearance
  details: ReactNode
  status: ReactNode
  controls: ReactNode
}) {
  return (
    <TopBarContent>
      <header data-conversation-header className="flex min-w-0 flex-1 items-center justify-between gap-2">
        <Popover>
          <h1 aria-label={role ? `${title} · ${role.label}` : title} className="min-w-0">
            <PopoverTrigger
              aria-label={tr('conversation.conversationDetails')}
              className="flex max-w-full items-center gap-1.5 rounded-md px-2 py-1.5 text-sm font-medium outline-none hover:bg-muted focus-visible:ring-3 focus-visible:ring-ring/50"
            >
              {role && <RoleIcon {...role} size={20} />}
              <bdi className="truncate">{title}</bdi>
              <ChevronDown aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
            </PopoverTrigger>
          </h1>
          <PopoverContent keepMounted align="start" aria-label={tr('conversation.conversationDetails')} className="space-y-2"
            render={(props, state) => <div {...props} role={state.open ? 'dialog' : undefined} />}
          >
            {details}
          </PopoverContent>
        </Popover>
        <div className="flex shrink-0 items-center justify-end gap-2">
          {controls}
          {status}
        </div>
      </header>
    </TopBarContent>
  )
}
