// One job: saying on the browser's tab how many things wait for the person.
import { useEffect } from 'react'
import type { Day } from '@/app/home'

export interface TabSign {
  readonly waiting: number
  /** Something that may wait could not be read: the number is what is known, never all. */
  readonly unsure: boolean
}

/** Nothing could be read. */
export const UNREAD: TabSign = { waiting: 0, unsure: true }

/** Nothing until the first reading, and nothing when nothing waits. */
export function signOf(day: Day | undefined, failed: boolean): TabSign | null {
  const waiting = day?.waiting.length ?? 0
  // What the agents are doing holds nothing that waits.
  const unsure = failed || (day?.unread.some(({ part }) => part !== 'turns') ?? false)
  return waiting === 0 && !unsure ? null : { waiting, unsure }
}

export function useTabSign(sign: TabSign | null): void {
  const mark = sign === null ? '' : `(${sign.waiting || ''}${sign.unsure ? '?' : ''}) `
  useEffect(() => {
    if (mark === '') return
    const plain = document.title
    document.title = mark + plain
    return () => { document.title = plain }
  }, [mark])
  const icon = sign === null ? null : sign.waiting > 0 ? DISC : RING
  useEffect(() => {
    const link = document.querySelector<HTMLLinkElement>('link[rel="icon"]')
    if (icon === null || link === null) return
    const plain = link.getAttribute('href') ?? ''
    link.setAttribute('href', icon)
    return () => link.setAttribute('href', plain)
  }, [icon])
}

/** The page's own icon under a mark that differs in shape too: a full disc when something waits, a ring
 * when that could not be read. */
const marked = (mark: string) => `data:image/svg+xml,${encodeURIComponent(
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><rect width="32" height="32" rx="7" fill="#0B0A0F"/>` +
  `<circle cx="13" cy="19" r="7" fill="#534AB7"/>${mark}</svg>`)}`
const DISC = marked('<circle cx="22" cy="10" r="10" fill="#0B0A0F"/><circle cx="22" cy="10" r="8" fill="#F5A623"/>')
const RING = marked('<circle cx="22" cy="10" r="10" fill="#0B0A0F"/><circle cx="22" cy="10" r="6" fill="none" stroke="#F5A623" stroke-width="3.5"/>')
