// One job: when something was, told for a glance.
import { useCallback } from 'react'
import { useLocale } from '@/i18n'

/** How long ago an instant was, in the shortest words of the chosen language that still tell it. */
export function useAgo(): (at: string | number) => string {
  const { locale } = useLocale()
  return useCallback(at => ago(typeof at === 'number' ? at : Date.parse(at), locale), [locale])
}

function ago(at: number, locale: string, now = Date.now()): string {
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

/** The time alone while the instant is today's, its date with it otherwise. */
export function useClock(): (at: number) => string {
  const { locale } = useLocale()
  return useCallback(at => {
    const day = new Date(at)
    return day.toLocaleString(locale === 'en' ? undefined : locale,
      day.toDateString() === new Date().toDateString() ? { timeStyle: 'short' } : { dateStyle: 'medium', timeStyle: 'short' })
  }, [locale])
}
