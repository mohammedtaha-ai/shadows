import { providerKey, type NativeChange } from '@/api/native-changes'
import type { NativeCli } from '@/api/native-extensions'

const memory = new Map<string, NativeChange>()
export function changeKey(cli: NativeCli, item: string, profile: string) {
  return JSON.stringify([...providerKey(cli), item, profile])
}

export function previousChange(cli: NativeCli, item: string, profile?: string): NativeChange | null {
  const match = (key: string, value: NativeChange) =>
    value.item_key === item && typeof value.command_id === 'string' &&
    typeof value.expected_profile === 'string' && typeof value.expected_revision === 'string' &&
    (value.action === 'install' || value.action === 'remove') &&
    (!profile || value.expected_profile === profile) &&
    changeKey(cli, item, value.expected_profile) === key
  for (const [key, value] of memory) if (match(key, value)) return value
  try {
    const prefix = JSON.stringify([...providerKey(cli), item]).slice(0, -1) + ','
    for (let i = 0; i < sessionStorage.length; i++) {
      const key = sessionStorage.key(i)
      if (!key?.startsWith(prefix)) continue
      const value = JSON.parse(sessionStorage.getItem(key) ?? 'null') as NativeChange | null
      if (value && match(key, value)) return value
    }
  } catch { /* A restricted browser may only allow in-memory recovery. */ }
  return null
}

export function remember(cli: NativeCli, body: NativeChange, clear = false) {
  const key = changeKey(cli, body.item_key, body.expected_profile)
  if (clear) memory.delete(key)
  else memory.set(key, body)
  try {
    if (clear) sessionStorage.removeItem(key)
    else sessionStorage.setItem(key, JSON.stringify(body))
    return true
  } catch { return false }
}
