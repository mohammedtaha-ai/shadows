// One job: a small surface beside some words, kept inside the window.
import { type ComponentProps, useLayoutEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { cn } from 'cn'

export interface Anchor { readonly top: number; readonly bottom: number; readonly left: number; readonly width: number }

const GAP = 8

export function Floating({ anchor, below = false, className, children, ...rest }: ComponentProps<'div'> & {
  anchor: Anchor
  /** Under the words first: a touch screen puts its own menu above them. */
  below?: boolean
}) {
  const ref = useRef<HTMLDivElement>(null)
  const [at, setAt] = useState<{ top: number; left: number } | null>(null)
  useLayoutEffect(() => {
    const node = ref.current
    if (node === null) return
    const place = () => {
      const { offsetWidth: width, offsetHeight: height } = node
      const above = anchor.top - height - GAP
      const under = anchor.bottom + GAP
      const fits = (top: number) => top >= GAP && top + height <= window.innerHeight - GAP
      const [first, second] = below ? [under, above] : [above, under]
      const top = fits(first) ? first : fits(second) ? second : Math.max(GAP, window.innerHeight - height - GAP)
      const left = Math.min(Math.max(GAP, anchor.left + anchor.width / 2 - width / 2), window.innerWidth - width - GAP)
      setAt(now => (now?.top === top && now.left === left ? now : { top, left }))
    }
    place()
    // The card grows as the person writes.
    if (typeof ResizeObserver === 'undefined') return
    const grown = new ResizeObserver(place)
    grown.observe(node)
    return () => grown.disconnect()
  }, [anchor, below])
  return createPortal(
    <div ref={ref} data-quote-layer {...rest} style={at ?? { top: 0, left: 0, visibility: 'hidden' }}
      className={cn('fixed z-50 rounded-xl border border-border bg-popover text-popover-foreground shadow-lg', className)}>
      {children}
    </div>,
    document.body,
  )
}
