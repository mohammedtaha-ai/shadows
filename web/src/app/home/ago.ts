import { useLocale } from '@/i18n'

/** How long ago an instant was, in the shortest words of the chosen language that still tell it. */
export function useAgo(): (iso: string) => string {
  const { locale } = useLocale()
  return iso => ago(iso, locale)
}

function ago(iso: string, locale: string, now = Date.now()): string {
  const at = Date.parse(iso)
  if (Number.isNaN(at)) return ''
  const words = new Intl.RelativeTimeFormat(locale, { style: 'short', numeric: 'auto' })
  const minutes = Math.floor((now - at) / 60_000)
  if (minutes < 1) return words.format(0, 'second')
  if (minutes < 60) return words.format(-minutes, 'minute')
  const hours = Math.floor(minutes / 60)
  if (hours < 24) return words.format(-hours, 'hour')
  const days = Math.floor(hours / 24)
  return days < 7 ? words.format(-days, 'day') : new Date(at).toLocaleDateString(locale, { month: 'short', day: 'numeric' })
}
