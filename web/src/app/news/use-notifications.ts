// One job: showing what is new outside the window, and leading back to its place.
import { linkOptions, useRouter } from '@tanstack/react-router'
import { useEffect, useRef } from 'react'
import { type Day, placeOf } from '@/app/home'
import { useLocale } from '@/i18n'
import { choose, useNewsChoice } from './choice'
import { placesInFront } from './in-front'
import { begin, take } from './ledger'
import { changeLedger } from './ledger-store'
import { kindAt, type NewsItem, newsOf } from './news'
import { useNewsWords } from './news-words'
import { useReach } from './reach'

const TODAY = linkOptions({ to: '/today' })

/** Where a thing is answered or read, and its address, by which a window says it is there. */
export function useNewsPlace() {
  const router = useRouter()
  const place = ({ project, row }: NewsItem) => {
    const { kind, at } = kindAt(row)
    return placeOf(project.project_id, kind, at)
  }
  return { place, path: (item: NewsItem) => router.buildLocation(place(item)).pathname }
}

export function useNotifications(day: Day | undefined, readAt: number | undefined): void {
  const choice = useNewsChoice()
  const allowed = useReach() === 'allowed'
  const { locale, direction } = useLocale()
  const words = useNewsWords()
  const { place, path } = useNewsPlace()
  const router = useRouter()
  /** What this tab shows, by tag, with the things each one tells. */
  const shown = useRef(new Map<string, { note: Notification; ids: ReadonlySet<string> }>())

  const tell = async (day: Day, readAt: number) => {
    const reading = { items: newsOf(day), readAt, whole: day.unread.length === 0 }
    const front = await placesInFront()
    const { tell: news } = await changeLedger(ledger => ledger === undefined
      ? { ledger: begin(reading), tell: null }
      : take(ledger, reading, item => choice[item.kind] && !front.has(path(item)), Date.now() / 1000))
    if (reading.whole) {
      const standing = new Set(reading.items.map(item => item.id))
      for (const [tag, { note, ids }] of shown.current) {
        if ([...ids].some(id => standing.has(id))) continue
        note.close()
        shown.current.delete(tag)
      }
    }
    if (news === null) return
    // Several have one page that holds them all; whoever has it open sees them come.
    const [only] = news.items
    const alone = news.items.length === 1 && only !== undefined
    if (!alone && front.has(TODAY.to)) return
    const { title, body } = words(news.items, choice)
    let note: Notification
    try {
      note = new Notification(title, { body, tag: news.tag, lang: locale, dir: direction })
    } catch {
      choose({ on: false, broken: true })
      return
    }
    note.onclick = () => {
      window.focus()
      note.close()
      void router.navigate(alone ? place(only) : TODAY)
    }
    shown.current.set(news.tag, { note, ids: new Set(news.items.map(item => item.id)) })
  }
  const latest = useRef(tell)
  useEffect(() => { latest.current = tell })

  const on = choice.on && allowed
  useEffect(() => {
    if (on && day !== undefined && readAt !== undefined) void latest.current(day, readAt)
  }, [on, day, readAt])
}
