import { useCallback } from 'react'
import { interpolate, type Messages } from './messages'
import { useLocale } from './provider'

/** A translate function for the current locale; empty Arabic falls back to English. */
export function useMessages<K extends string>(messages: Messages<K>) {
  const { locale } = useLocale()
  return useCallback((key: K, values?: Record<string, string | number>): string => {
    const text = messages[locale][key] || messages.en[key]
    return interpolate(text, values)
  }, [messages, locale])
}
