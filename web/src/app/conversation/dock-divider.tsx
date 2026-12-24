import { useRef, type KeyboardEvent } from 'react'
import { useLocale, useMessages } from '@/i18n'
import { conversationMessages } from './conversation-messages'

export function DockDivider({ width, min, max, onWidthChange }: {
  width: number
  min: number
  max: number
  onWidthChange: (width: number) => void
}) {
  const t = useMessages(conversationMessages)
  const { direction } = useLocale()
  // The panel is on the end side: dragging toward the start widens it, in either direction.
  const toward = direction === 'rtl' ? -1 : 1
  const drag = useRef<{ pointerId: number; x: number; width: number } | null>(null)
  const change = (next: number) => onWidthChange(Math.max(min, Math.min(max, Math.round(next))))
  const keyDown = (event: KeyboardEvent) => {
    const targets: Record<string, number> = {
      ArrowLeft: width + 24 * toward,
      ArrowRight: width - 24 * toward,
      Home: min,
      End: max,
    }
    const target = targets[event.key]
    if (target === undefined) return
    event.preventDefault()
    change(target)
  }

  return (
    <div role="separator" aria-label={t('resizePanel')} aria-orientation="vertical"
      aria-valuenow={width} aria-valuemin={min} aria-valuemax={max} aria-valuetext={t('pixels', { width })}
      tabIndex={0} onKeyDown={keyDown}
      className="relative w-2 shrink-0 touch-none cursor-col-resize bg-border/40 hover:bg-accent/30 focus-visible:bg-accent/30 focus-visible:outline-2 focus-visible:outline-accent-line"
      onPointerDown={event => {
        if (!event.isPrimary || event.button !== 0) return
        drag.current = { pointerId: event.pointerId, x: event.clientX, width }
        event.currentTarget.setPointerCapture?.(event.pointerId)
      }}
      onPointerMove={event => {
        const start = drag.current
        if (start?.pointerId === event.pointerId) change(start.width + (start.x - event.clientX) * toward)
      }}
      onPointerUp={event => {
        if (drag.current?.pointerId === event.pointerId) drag.current = null
      }}
      onPointerCancel={event => {
        if (drag.current?.pointerId === event.pointerId) drag.current = null
      }}
      onLostPointerCapture={event => {
        if (drag.current?.pointerId === event.pointerId) drag.current = null
      }}
    >
      <span className="absolute inset-y-[calc(50%-10px)] start-0.5 w-0.5 rounded-full bg-muted-foreground/60" aria-hidden />
    </div>
  )
}
