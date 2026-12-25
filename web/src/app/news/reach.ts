// One job: whether this browser can show a notification of ours now, and asking it to.
import { useSyncExternalStore } from 'react'
import { capabilities } from '@/desktop'
import { locks } from './in-front'

export type Reach =
  /** The desktop window shows none. */
  | 'desktop'
  /** The browser has none, or only for safe addresses. */
  | 'missing'
  | 'blocked' | 'unasked' | 'allowed'

function reach(): Reach {
  if (capabilities.localCore) return 'desktop'
  // Without locks a tab cannot know that the person already has the place in front of them in another.
  if (typeof Notification === 'undefined' || locks() === undefined) return 'missing'
  return Notification.permission === 'granted' ? 'allowed' : Notification.permission === 'denied' ? 'blocked' : 'unasked'
}

const listeners = new Set<() => void>()
const tell = () => { for (const listener of listeners) listener() }

/** The person may change it in the browser's own settings, which not every browser announces. */
function subscribe(listener: () => void) {
  listeners.add(listener)
  window.addEventListener('focus', listener)
  let status: PermissionStatus | undefined
  let over = false
  void navigator.permissions?.query({ name: 'notifications' }).then(answer => {
    if (over) return
    status = answer
    status.addEventListener('change', listener)
  }, () => {})
  return () => {
    over = true
    listeners.delete(listener)
    window.removeEventListener('focus', listener)
    status?.removeEventListener('change', listener)
  }
}

export const useReach = (): Reach => useSyncExternalStore(subscribe, reach)

/** The browser's own question. It is asked only from a press, and a person may close it unanswered. */
export async function askBrowser(): Promise<Reach> {
  if (reach() === 'unasked') await Notification.requestPermission()
  tell()
  return reach()
}
