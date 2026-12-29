import { formatDate, tr } from '@/i18n'
/** How long ago an instant was, in the shortest words that still tell it. */
export function ago(iso: string, now = Date.now()): string {
  const at = Date.parse(iso)
  if (Number.isNaN(at)) return ''
  const minutes = Math.floor((now - at) / 60_000)
  if (minutes < 1) return tr('home.justNow')
  if (minutes < 60) return tr('home.minAgo', { minutes })
  const hours = Math.floor(minutes / 60)
  if (hours < 24) return tr('home.hAgo', { hours })
  const days = Math.floor(hours / 24)
  return days < 7 ? tr('home.dAgo', { days }) : formatDate(at, { month: 'short', day: 'numeric' })
}
