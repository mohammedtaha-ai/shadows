// One job: the desktop's open pages, as the panel shows them.
import { useEffect, useState } from 'react'
import { browser, type BrowserView } from '@/desktop'

/** Pages change their own address without telling anyone, so the shown one is asked. */
const ASK = 1000

export function useBrowser(): BrowserView | null {
  const [view, setView] = useState<BrowserView | null>(null)
  useEffect(() => {
    let left = false, off: (() => void) | undefined
    const receive = (next: BrowserView) => {
      if (!left) setView(now => now !== null && now.revision > next.revision ? now : next)
    }
    void browser.listen(receive).then(dispose => { if (left) dispose(); else off = dispose })
    void browser.state().then(receive).catch(() => {})
    const timer = setInterval(() => { if (document.visibilityState === 'visible') void browser.state().then(receive).catch(() => {}) }, ASK)
    return () => { left = true; off?.(); clearInterval(timer) }
  }, [])
  return view
}
