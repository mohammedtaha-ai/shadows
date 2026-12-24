
import { useEffect, useRef } from 'react'
import { useMessages } from '@/i18n'
import type { SlashCommand } from '@/stream'
import { conversationMessages } from './conversation-messages'

export function SlashMenu({
  items,
  highlighted,
  onPick,
  onHighlight,
}: {
  items: readonly SlashCommand[]
  highlighted: number
  onPick: (command: SlashCommand) => void
  onHighlight: (index: number) => void
}) {
  const t = useMessages(conversationMessages)
  const active = useRef<HTMLLIElement | null>(null)
  // Braces keep scrollIntoView's Promise out of the effect's cleanup return value.
  useEffect(() => {
    active.current?.scrollIntoView({ block: 'nearest' })
  }, [highlighted])
  const current = items[highlighted]
  return (
    <div className="absolute inset-x-0 bottom-full pointer-events-none mb-2 flex items-start gap-2 *:pointer-events-auto">
      <ul
        role="listbox"
        aria-label={t('commands')}
        dir="ltr"
        className="max-h-80 w-72 max-w-[60%] shrink-0 overflow-y-auto rounded-lg border border-border bg-popover p-1 text-sm shadow-md"
      >
        {items.map((command, i) => (
          <li
            key={command.name}
            ref={i === highlighted ? active : undefined}
            role="option"
            aria-selected={i === highlighted}
            data-name={command.name}
            onMouseEnter={() => onHighlight(i)}
            onMouseDown={(e) => {
              e.preventDefault() // keep the textarea's focus
              onPick(command)
            }}
            className={`cursor-pointer truncate rounded px-2 py-1 ${i === highlighted ? 'bg-accent text-accent-foreground' : 'text-foreground'}`}
          >
            {command.name}
          </li>
        ))}
      </ul>
      {current !== undefined && current.description !== '' && (
        <p
          dir="auto"
          className="max-h-80 max-w-xs min-w-0 overflow-y-auto rounded-lg border border-border bg-popover p-2 text-xs text-muted-foreground shadow-md"
        >
          {current.description}
        </p>
      )}
    </div>
  )
}
