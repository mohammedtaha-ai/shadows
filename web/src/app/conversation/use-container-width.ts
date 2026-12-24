// One job: how wide the row that holds a page and its side panel is.

import { type RefObject, useLayoutEffect, useRef, useState } from 'react'

/** Null until the row is on screen. A side panel needs `NARROW` to stand beside its page. */
export function useContainerWidth(): { ref: RefObject<HTMLDivElement | null>; width: number | null; narrow: boolean } {
  const ref = useRef<HTMLDivElement>(null)
  const [width, setWidth] = useState<number | null>(null)
  useLayoutEffect(() => {
    const container = ref.current
    if (container === null) return
    const now = container.getBoundingClientRect().width
    if (now > 0) setWidth(Math.floor(now))
    const observer = new ResizeObserver(entries => {
      const next = entries[0]?.contentRect.width
      if (next !== undefined && next > 0) setWidth(Math.floor(next))
    })
    observer.observe(container)
    return () => observer.disconnect()
  }, [])
  return { ref, width, narrow: width !== null && width < NARROW }
}

const NARROW = 736
