import type { ComponentProps, ReactNode } from 'react'
import { cn } from 'cn'
import { ArrowUp } from 'lucide-react'
import { Button } from '@/components/ui/button'

export function ComposerFrame({ children, centered = false, ...events }: ComponentProps<'div'> & {
  /** A new conversation's box sits in the middle of its page, a step narrower. */
  centered?: boolean
}) {
  return (
    <div className={centered ? 'w-full px-4' : 'bg-background px-4 pt-2 pb-3'}>
      <div {...events} className={cn('mx-auto', centered ? 'max-w-2xl space-y-2.5' : 'max-w-3xl space-y-2')} data-composer-frame>
        {children}
      </div>
    </div>
  )
}

export function ComposerInput({ input, overlay, tools, action }: {
  input: ComponentProps<'textarea'>
  overlay?: ReactNode
  /** What sits at the box's foot, across from the action. */
  tools?: ReactNode
  action: ReactNode
}) {
  return (
    <div data-composer-input className="surface-glow rounded-xl p-2 transition-colors duration-150 focus-within:border-foreground/30">
      <div className="relative min-w-0">
        {/* field-sizing-content grows the box with its text; rows is ignored under it, so
            min-h-14.75 keeps the empty box at its two-line height. rows stays for engines without it.
            dir=auto lets the text take its own direction, Arabic right to left, as messages do. */}
        <textarea {...input} rows={2} dir="auto"
          className="block field-sizing-content max-h-60 min-h-14.75 w-full resize-none overflow-y-auto bg-transparent px-2 py-0.5 text-start text-[0.9375rem]/6 text-foreground outline-none placeholder:text-faint-foreground" />
        {overlay}
      </div>
      <div className="flex items-center gap-1">
        <div className="flex min-w-0 flex-1 items-center gap-0.5">{tools}</div>
        {action}
      </div>
    </div>
  )
}

export function ComposerSendButton({ label, disabled, onClick, type = 'button', idle = false }: {
  label: string
  disabled: boolean
  onClick?: () => void
  type?: 'button' | 'submit'
  /** The box is empty: the button leaves its place to whatever stands there. */
  idle?: boolean
}) {
  return (
    <Button type={type} onClick={onClick} disabled={disabled} size="icon-sm" aria-label={label} title={label}
      className={cn('transition-opacity', idle ? 'disabled:opacity-0' : 'disabled:opacity-30')}>
      <ArrowUp aria-hidden />
    </Button>
  )
}
