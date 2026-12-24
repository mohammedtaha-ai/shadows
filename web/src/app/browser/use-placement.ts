// One job: keeping the native page over the empty place the panel leaves for it. The page is drawn
// above everything here, so it leaves the screen while a menu or a dialog needs the same place.
import { useEffect, useRef, useState, type RefObject } from 'react'
import { browser, type BrowserPlace } from '@/desktop'

export interface Fit { readonly device: number | null; readonly zoom: number }

/** The page's own rectangle: a device is as wide as it is, or shrunk to fit. */
export function pagePlace(area: DOMRect, { device, zoom }: Fit): Omit<BrowserPlace, 'visible'> {
  const width = device === null ? area.width : Math.min(area.width, device)
  return {
    x: Math.round(area.left + (area.width - width) / 2), y: Math.round(area.top),
    width: Math.round(width), height: Math.round(area.height),
    zoom: device === null ? zoom : width / device,
  }
}

/** Whether something of ours lies over the place, asked at points across it. */
function covered(place: HTMLElement, area: DOMRect): boolean {
  const steps = [0.02, 0.25, 0.5, 0.75, 0.98]
  return steps.some(x => steps.some(y => {
    const top = document.elementFromPoint(area.left + area.width * x, area.top + area.height * y)
    return top !== null && !place.contains(top)
  }))
}

/** Answers whether the page had to leave its place, after `leaving`. */
export function usePlacement(place: RefObject<HTMLElement | null>, fit: Fit, has: boolean, leaving: () => Promise<void>): boolean {
  const [hiding, setHiding] = useState(false)
  const { device, zoom } = fit
  const leave = useRef(leaving)
  useEffect(() => { leave.current = leaving })
  useEffect(() => {
    let frame = 0, sent = '', count = 0, over = false, asked = 0
    const follow = () => {
      frame = requestAnimationFrame(follow)
      const element = place.current
      if (element === null) return
      const area = element.getBoundingClientRect()
      const shown = area.width > 40 && area.height > 40 && document.visibilityState === 'visible'
      // A cover is looked for a few times a second; the place itself is followed at every frame.
      if (count++ % 4 === 0) over = shown && covered(element, area)
      const hidden = shown && over
      const next = { ...pagePlace(area, { device, zoom }), visible: has && shown && !hidden }
      const key = JSON.stringify([next, shown])
      if (key === sent) return
      sent = key
      setHiding(hidden)
      const turn = ++asked
      const go = () => { if (turn === asked) void browser.place(next).catch(() => {}) }
      if (hidden && has) void leave.current().then(go, go)
      else go()
    }
    follow()
    return () => { cancelAnimationFrame(frame) }
  }, [place, device, zoom, has])
  // Only the panel's own end takes the pages away: a new width or zoom moves them.
  useEffect(() => () => { void browser.place(null).catch(() => {}) }, [])
  return hiding
}
