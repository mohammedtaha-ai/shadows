import { useRef, type KeyboardEvent } from 'react'
import { useLocale, useMessages } from '@/i18n'
import { conversationMessages } from '../conversation/conversation-messages'

export function PanelDivider({ width, min, max, onWidthChange }: {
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
      className="group/divider relative z-10 -mx-1 w-2 shrink-0 touch-none cursor-col-resize outline-none"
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
      <span className="absolute inset-y-0 start-[3.5px] w-px bg-border transition-colors group-hover/divider:w-0.5 group-hover/divider:bg-accent-line group-focus-visible/divider:w-0.5 group-focus-visible/divider:bg-accent-line" aria-hidden />
    </div>
  )
}
