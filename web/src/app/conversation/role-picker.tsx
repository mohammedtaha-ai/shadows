import { said, tr, word } from '@/i18n'
import { ChevronDown } from 'lucide-react'
import type { ProjectRole } from '@/api/conversation-roles'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu, DropdownMenuContent, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { RoleIcon } from '../role-icon'

export function RolePicker({ role, roles, harness, onPick }: {
  role: string; roles: ProjectRole[]; harness: string; onPick: (value: string) => void
}) {
  const options = roles.filter(r => r.entry_modes.includes('standalone'))
  const selected = options.find(r => r.id === role)
  const forCli = (item: typeof options[number]) =>
    item.harnesses.find(h => h.kind === harness && h.entry_mode === 'standalone')
  return <DropdownMenu>
    <DropdownMenuTrigger render={<Button variant="outline" size="sm" title={tr('conversation.agentRole')} aria-label={word(selected?.label ?? role)} disabled={!options.length} />}>
      <RoleIcon role={role} label={word(selected?.label ?? role)} iconKey={selected?.icon_key} tone={selected?.tone} />
      {selected ? word(selected.label) : role === 'planner' ? tr('conversation.planner') : role}
      <ChevronDown aria-hidden />
    </DropdownMenuTrigger>
    <DropdownMenuContent align="end" className="max-w-[min(20rem,90vw)]">
      <DropdownMenuRadioGroup value={role} onValueChange={onPick}>
        {options.map(item => {
          const choice = forCli(item)
          return <DropdownMenuRadioItem key={item.id} value={item.id} disabled={!choice?.available}>
            <RoleIcon role={item.id} label={word(item.label)} iconKey={item.icon_key} tone={item.tone} />
            <span>{word(item.label)}
              {!choice?.available && <span className="block whitespace-normal text-xs">{choice?.reason ? said(choice.reason) : tr('conversation.unavailableForThisCli')}</span>}
            </span>
          </DropdownMenuRadioItem>
        })}
      </DropdownMenuRadioGroup>
    </DropdownMenuContent>
  </DropdownMenu>
}
