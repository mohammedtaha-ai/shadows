// One job: one turn setting as a menu under its present choice.

import { cn } from 'cn'
import { ChevronDown } from 'lucide-react'
import { useId } from 'react'
import type { Choice } from '@/api/sessions'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { labelOf } from './turn-settings'

/** A choice that cannot be picked is shown disabled with the reason the session
 * gave; `describe` adds a line saying what one allows. */
export function SettingMenu({
  title,
  options,
  value,
  onChange,
  disabled = false,
  describe,
  quiet = false,
  joined = false,
  open,
  onOpenChange,
}: {
  /** Another setting follows it closely and carries the arrow for both. */
  joined?: boolean
  title: string
  options: readonly Choice[]
  value: string
  onChange: (id: string) => void
  disabled?: boolean
  describe?: (id: string) => string | null
  /** Reads as a note on the choice before it, as the effort does on the model. */
  quiet?: boolean
  /** Held by the composer when `/model` or `/effort` may open it. */
  open?: boolean
  onOpenChange?: (open: boolean) => void
}) {
  const triggerId = useId()
  return (
    <DropdownMenu open={open} onOpenChange={onOpenChange}>
      <DropdownMenuTrigger
        id={triggerId}
        aria-labelledby={`${triggerId} ${triggerId}-choice`}
        render={
          <Button
            variant="ghost"
            size="sm"
            title={title}
            aria-label={title}
            disabled={disabled}
            className={cn('text-sm font-normal', quiet ? 'text-muted-foreground' : 'text-foreground', joined && 'pe-1', quiet && 'ps-1')}
          />
        }
      >
        <span id={`${triggerId}-choice`} className="truncate">{labelOf(options, value)}</span>
        {!joined && <ChevronDown aria-hidden className="text-muted-foreground" />}
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" side="top">
        <DropdownMenuGroup>
          <DropdownMenuLabel>{title}</DropdownMenuLabel>
          <DropdownMenuRadioGroup value={value} onValueChange={(v: string) => onChange(v)}>
            {options.map((o) => (
              <DropdownMenuRadioItem key={o.id} value={o.id} disabled={!o.enabled}>
                <span className="flex flex-col">
                  <span>{o.label}</span>
                  {describe?.(o.id) != null && (
                    <span className="max-w-64 text-xs text-muted-foreground">
                      {describe(o.id)}
                    </span>
                  )}
                  {!o.enabled && o.reason !== null && (
                    <span className="text-xs text-muted-foreground">{o.reason}</span>
                  )}
                </span>
              </DropdownMenuRadioItem>
            ))}
          </DropdownMenuRadioGroup>
        </DropdownMenuGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
