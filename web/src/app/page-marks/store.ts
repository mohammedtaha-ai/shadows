// One job: the marks that wait to be sent, for the browser panel that draws them and the message box
// that sends them. A page that is left keeps its marks here, with the last picture taken of them.
import { useEffect, useSyncExternalStore } from 'react'
import { browser, type PageMark, type PageMarked } from '@/desktop'
import { describePages } from './describe'
import { pictureFile } from './picture'

export interface MarkedGroup {
  readonly tab: number
  readonly url: string
  readonly title: string
  /** Whether the page still shows them. */
  readonly live: boolean
  readonly marks: readonly PageMark[]
  readonly picture: string | null
}
export interface PreparedMarks { readonly text: string; readonly images: readonly { key: string; file: File }[]; readonly groups: readonly MarkedGroup[] }

let groups: readonly MarkedGroup[] = []
let prepared: PreparedMarks | null = null
const listeners = new Set<() => void>()
const timers = new Map<number, ReturnType<typeof setTimeout>>()

function set(next: readonly MarkedGroup[]) {
  groups = next
  listeners.forEach(listener => listener())
}
const subscribe = (listener: () => void) => { listeners.add(listener); return () => { listeners.delete(listener) } }
export const usePageMarks = () => useSyncExternalStore(subscribe, () => groups)

export const nextMark = () => Math.max(0, ...groups.flatMap(group => group.marks.map(mark => mark.id))) + 1

export function receiveMarks({ tab, url, title, marks }: PageMarked): void {
  const live = groups.find(group => group.tab === tab && group.live)
  if (live !== undefined && live.url !== url) set(groups.map(group => group === live ? { ...group, live: false } : group))
  const same = live?.url === url ? live : undefined
  if (marks.length === 0) return same && set(groups.filter(group => group !== same))
  const next: MarkedGroup = { tab, url, title, live: true, marks, picture: same?.picture ?? null }
  set(same ? groups.map(group => group === same ? next : group) : [...groups, next])
  // For the day the page is left before the marks are sent.
  clearTimeout(timers.get(tab))
  timers.set(tab, setTimeout(() => {
    void browser.markPicture(tab, false).then(({ png }) => {
      set(groups.map(group => group.tab === tab && group.live && group.marks === marks ? { ...group, picture: png } : group))
    }).catch(() => {})
  }, 350))
}

export function closedTabs(open: readonly number[]): void {
  if (groups.some(group => group.live && !open.includes(group.tab)))
    set(groups.map(group => open.includes(group.tab) ? group : { ...group, live: false }))
}

export function removeMark(group: MarkedGroup, id: number): void {
  if (group.live) void browser.changeMarks(group.tab, { kind: 'remove', id }).catch(() => {})
  const marks = group.marks.filter(mark => mark.id !== id)
  set(groups.flatMap(other => other !== group ? [other] : marks.length === 0 ? [] : [{ ...other, marks }]))
}

/** The same answer until a mark changes, so a retry sends the very same message. */
export async function prepareMarks(): Promise<PreparedMarks | null> {
  const before = groups
  if (before.length === 0) return null
  const known = prepared
  if (known !== null && known.groups.length === before.length && known.groups.every((group, index) => group.marks === before[index]!.marks)
    && known.images.every(image => (image as { error?: Error }).error === undefined)) return known
  const pictures = await Promise.all(before.map(async group => {
    if (!group.live) return group.picture
    try { return (await browser.markPicture(group.tab, true)).png } catch { return group.picture }
  }))
  const images = []
  for (const png of pictures) if (png !== null) images.push({ key: crypto.randomUUID(), file: await pictureFile(png) })
  return prepared = { text: describePages(before), images, groups: before }
}

/** Core took the message: its marks leave the page and the message box. */
export function marksSent(sent: PreparedMarks): void {
  for (const group of sent.groups) if (group.live) {
    void browser.changeMarks(group.tab, { kind: 'clear' }).then(() => browser.changeMarks(group.tab, { kind: 'leave' })).catch(() => {})
  }
  const gone = new Set(sent.groups.map(group => `${group.tab} ${group.url}`))
  set(groups.filter(group => !gone.has(`${group.tab} ${group.url}`)))
}

/** The prepared message went on by another way, with these marks in it. */
export function dropMarks(): void {
  if (prepared !== null && groups.length > 0) marksSent(prepared)
}

/** The panel's ear: what the page's layer says, for as long as the panel is there. */
export function useMarkEvents(hear: (marked: PageMarked) => void): void {
  useEffect(() => {
    let left = false, off: (() => void) | undefined
    void browser.listenMarks(marked => { receiveMarks(marked); hear(marked) }).then(dispose => { if (left) dispose(); else off = dispose })
    return () => { left = true; off?.() }
  }, [hear])
}
