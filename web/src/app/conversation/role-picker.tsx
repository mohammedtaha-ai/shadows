import { ChevronDown } from 'lucide-react'
import { Link } from '@tanstack/react-router'
import type { ProjectRole } from '@/api/conversation-roles'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu, DropdownMenuContent, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { useMessages } from '@/i18n'
import { RoleIcon } from '../role-icon'
import { conversationMessages } from './conversation-messages'

export function RolePicker({ projectId, role, roles, harness, onPick }: {
  projectId: string; role: string; roles: ProjectRole[]; harness: string; onPick: (value: string) => void
}) {
  const t = useMessages(conversationMessages)
  const options = roles.filter(r => r.entry_modes.includes('standalone'))
  const selected = options.find(r => r.id === role)
  const forCli = (item: typeof options[number]) =>
    item.harnesses.find(h => h.kind === harness && h.entry_mode === 'standalone')
  const setup = options.some(item => forCli(item)?.recovery === 'settings')
  return <DropdownMenu>
    <DropdownMenuTrigger render={<Button variant="ghost" size="sm" title={t('agentRole')} aria-label={selected?.label ?? role} disabled={!options.length} className="text-sm font-normal" />}>
      <RoleIcon role={role} label={selected?.label ?? role} iconKey={selected?.icon_key} tone={selected?.tone} />
      {selected?.label ?? (role === 'planner' ? t('planner') : role)}
      <ChevronDown aria-hidden className="text-muted-foreground" />
    </DropdownMenuTrigger>
    <DropdownMenuContent align="start" className="max-w-[min(20rem,90vw)]">
      <DropdownMenuRadioGroup value={role} onValueChange={onPick}>
        {options.map(item => {
          const choice = forCli(item)
          return <DropdownMenuRadioItem key={item.id} value={item.id} disabled={!choice?.available}>
            <RoleIcon role={item.id} label={item.label} iconKey={item.icon_key} tone={item.tone} />
            <span>{item.label}
              {!choice?.available && <span className="block whitespace-normal text-xs">{choice?.reason ?? t('unavailableForCli')}</span>}
            </span>
          </DropdownMenuRadioItem>
        })}
      </DropdownMenuRadioGroup>
      {setup && <Link to="/projects/$projectId/settings" params={{ projectId }}
        search={{ setup: 'ui-ux' }} target="_blank" rel="noopener" className="block p-2 text-xs text-primary underline">
        {t('setupDesignerTab')}
      </Link>}
    </DropdownMenuContent>
  </DropdownMenu>
}
