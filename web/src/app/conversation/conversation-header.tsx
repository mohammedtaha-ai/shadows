// One job: the open conversation's name, state and controls, in the shell's bar.
import { ChevronDown } from 'lucide-react'
import { useId, type ReactNode } from 'react'
import type { RoleAppearance } from '@/api/conversation-roles'
import { TopBarContent } from '@/app/shell/top-bar'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { RoleIcon } from '../role-icon'
import { useMessages } from '@/i18n'
import { conversationMessages } from './conversation-messages'

export function ConversationHeader({ title, agent, role, details, status, controls }: {
  title: string
  /** Who answers, for a conversation that has no role to show. */
  agent?: string
  role?: RoleAppearance
  details: ReactNode
  status: ReactNode
  controls: ReactNode
}) {
  const t = useMessages(conversationMessages)
  const triggerId = useId()
  return (
    <TopBarContent>
      <header data-conversation-header className="flex min-w-0 flex-1 items-center gap-2">
        <Popover>
          <h1 aria-label={role ? `${title} · ${role.label}` : title} className="min-w-0">
            <PopoverTrigger
              id={triggerId}
              aria-labelledby={`${triggerId}-title ${triggerId}`}
              aria-label={t('conversationDetails')}
              className="-ms-2 flex max-w-full items-center gap-1.5 rounded-md px-2 py-1.5 text-sm font-medium outline-none hover:bg-muted focus-visible:ring-3 focus-visible:ring-ring/50"
            >
              {role && <RoleIcon {...role} size={20} />}
              <bdi id={`${triggerId}-title`} className="truncate">{title}</bdi>
              <ChevronDown aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
            </PopoverTrigger>
          </h1>
          {agent !== undefined && <bdi className="min-w-0 shrink truncate text-xs text-muted-foreground max-sm:hidden">{agent}</bdi>}
          <PopoverContent keepMounted align="start" aria-label={t('conversationDetails')} className="space-y-2"
            render={(props, state) => <div {...props} role={state.open ? 'dialog' : undefined} />}
          >
            {details}
          </PopoverContent>
        </Popover>
        <div className="ms-auto flex shrink-0 items-center justify-end gap-2">
          {controls}
          {status}
        </div>
      </header>
    </TopBarContent>
  )
}
