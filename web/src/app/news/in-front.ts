// One job: which places the person has in front of them, known to every tab of this browser.
import { useEffect } from 'react'

const PREFIX = 'shadows.in-front:'

/** An address the browser does not trust has none, whatever its type says; some web views hold null. */
export const locks = (): LockManager | undefined => (navigator as { locks?: LockManager | null }).locks ?? undefined

/** Says where this window is for as long as the person works in it. A lock goes with its tab, so a tab
 * that crashed never stays in front. */
export function useInFront(path: string): void {
  useEffect(() => {
    const manager = locks()
    if (manager === undefined) return
    let release: (() => void) | undefined
    const look = () => {
      const inFront = document.visibilityState === 'visible' && document.hasFocus()
      if (inFront === (release !== undefined)) return
      release?.()
      release = inFront ? hold(manager, PREFIX + path) : undefined
    }
    look()
    window.addEventListener('focus', look)
    window.addEventListener('blur', look)
    document.addEventListener('visibilitychange', look)
    return () => {
      window.removeEventListener('focus', look)
      window.removeEventListener('blur', look)
      document.removeEventListener('visibilitychange', look)
      release?.()
    }
  }, [path])
}

function hold(manager: LockManager, name: string): () => void {
  let release = () => {}
  const over = new Promise<void>(resolve => { release = resolve })
  void manager.request(name, { mode: 'shared' }, () => over).catch(() => {})
  return release
}

export async function placesInFront(): Promise<ReadonlySet<string>> {
  const { held = [] } = await locks()?.query() ?? {}
  return new Set(held.flatMap(({ name }) => name?.startsWith(PREFIX) ? [name.slice(PREFIX.length)] : []))
}
