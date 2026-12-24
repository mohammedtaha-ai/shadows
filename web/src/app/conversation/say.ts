// One job: let a plain function word its text in either language, with English as its default.

import { interpolate, type Messages } from '@/i18n/messages'

/** The translate function `useMessages` gives, for a catalog of keys `K`. */
export type Say<K extends string> = (key: K, values?: Record<string, string | number>) => string

/** The English of a catalog, so a helper called without a translator reads as it always did. */
export function inEnglish<K extends string>(messages: Messages<K>): Say<K> {
  return (key, values) => interpolate(messages.en[key], values)
}
