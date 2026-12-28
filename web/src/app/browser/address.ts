// One job: what a person typed in the address bar, as an address.
import { tr } from '@/i18n'
const SEARCH = 'https://duckduckgo.com/?q='

/** An address goes there, `localhost:3000` included; anything else is searched for. */
export function toAddress(typed: string): string | null {
  const text = typed.trim()
  if (text === '') return null
  if (/^https?:\/\//i.test(text)) return URL.canParse(text) ? text : SEARCH + encodeURIComponent(text)
  const host = /^(\[[\da-f:]+\]|[^\s/:?#]+)(:\d{1,5})?([/?#]\S*)?$/i.exec(text)
  if (host === null) return SEARCH + encodeURIComponent(text)
  const [, name] = host
  const here = name === 'localhost' || name.endsWith('.localhost') || name.startsWith('[') || /^\d+(\.\d+){3}$/.test(name)
  if (!here && !/\.[a-z][a-z\d-]+$/i.test(name)) return SEARCH + encodeURIComponent(text)
  const address = `${here ? 'http' : 'https'}://${text}`
  return URL.canParse(address) ? address : SEARCH + encodeURIComponent(text)
}

/** How a tab without a title is called. */
export function shortAddress(url: string): string {
  if (!URL.canParse(url)) return tr('browser.newTab')
  const { host, pathname } = new URL(url)
  return pathname === '/' ? host : host + pathname
}
