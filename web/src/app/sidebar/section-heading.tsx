// One job: a sidebar group's heading, which folds the group and may carry an action.

import { cn } from 'cn'
import { ChevronDown } from 'lucide-react'
import type { ReactNode } from 'react'

export function SectionHeading({ label, title, open, controls, onToggle, mark, action, current = false }: {
  label: string
  /** What the heading's own words leave out, such as a project's folder. */
  title?: string
  open: boolean
  controls: string
  onToggle: () => void
  mark?: ReactNode
  /** Shown on hover, on focus and on touch, at the heading's end. */
  action?: ReactNode
  current?: boolean
}) {
  return (
    <div className="group/heading relative flex items-center">
      <button
        type="button"
        onClick={onToggle}
        aria-expanded={open}
        aria-controls={controls}
        title={title}
        className={cn(
          'flex h-7 min-w-0 flex-1 items-center gap-1.5 rounded-lg ps-2.5 pe-8 text-start text-[0.8125rem] font-medium outline-none hover:text-sidebar-foreground focus-visible:ring-2 focus-visible:ring-ring/60',
          current ? 'text-sidebar-foreground' : 'text-muted-foreground',
        )}
      >
        <span dir="auto" className="min-w-0 truncate">{label}</span>
        <ChevronDown aria-hidden className={cn('size-3.5 shrink-0 transition-transform duration-150 motion-reduce:transition-none', !open && '-rotate-90 rtl:rotate-90')} />
        {mark}
      </button>
      {action !== undefined && (
        <span className="absolute end-1 flex opacity-0 transition-opacity group-hover/heading:opacity-100 focus-within:opacity-100 pointer-coarse:opacity-100">
          {action}
        </span>
      )}
    </div>
  )
}
