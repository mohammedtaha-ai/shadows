// One job: moving between the Shadows and AYLUL workspaces, by the menu that
// says what each is for or by the two-way switch.

import { cn } from 'cn'
import { CodeXml, Menu, MessagesSquare } from 'lucide-react'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu, DropdownMenuContent, DropdownMenuRadioGroup, DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { useMessages } from '@/i18n'
import { sidebarMessages } from './messages'
import type { Workspace } from './workspace'

const WORKSPACES = [
  { id: 'aylul', label: 'AYLUL', description: 'aylulHelp', icon: MessagesSquare },
  { id: 'shadows', label: 'Shadows', description: 'shadowsHelp', icon: CodeXml },
] as const

interface Props {
  workspace: Workspace
  onSwitch: (next: Workspace) => void
}

export function WorkspaceMenu({ workspace, onSwitch }: Props) {
  const t = useMessages(sidebarMessages)
  return (
    <DropdownMenu>
      <DropdownMenuTrigger render={<Button variant="ghost" size="icon-sm" aria-label={t('workspace')} />}>
        <Menu aria-hidden />
        <span className="sr-only">{WORKSPACES.find((w) => w.id === workspace)?.label}</span>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="min-w-64">
        <DropdownMenuRadioGroup
          value={workspace}
          onValueChange={(v) => { if (v !== workspace) onSwitch(v as Workspace) }}
        >
          {WORKSPACES.map(({ id, label, description, icon: Icon }) => (
            <DropdownMenuRadioItem key={id} value={id} className="items-start py-2">
              <Icon aria-hidden className="mt-0.5" />
              <span className="flex flex-col gap-0.5">
                <span className="font-medium">{label}</span>
                <span className="text-xs text-muted-foreground">{t(description)}</span>
              </span>
            </DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

export function WorkspaceSwitch({ workspace, onSwitch }: Props) {
  const t = useMessages(sidebarMessages)
  return (
    <div role="group" aria-label={t('switchWorkspace')} className="flex rounded-lg bg-foreground/6">
      {WORKSPACES.map(({ id, label, description, icon: Icon }) => (
        <Tooltip key={id}>
          <TooltipTrigger render={
            <button
              type="button"
              aria-label={label}
              aria-pressed={workspace === id}
              onClick={() => { if (workspace !== id) onSwitch(id) }}
              className={cn(
                'flex h-7 w-9 items-center justify-center rounded-lg outline-none focus-visible:ring-2 focus-visible:ring-ring/60 [&_svg]:size-4',
                workspace === id ? 'bg-foreground/22 text-sidebar-foreground' : 'text-sidebar-foreground/85 hover:text-sidebar-foreground',
              )}
            >
              <Icon aria-hidden />
            </button>
          } />
          <TooltipContent side="bottom">{label} · {t(description)}</TooltipContent>
        </Tooltip>
      ))}
    </div>
  )
}
