// The browser's Web Locks, for a test environment without them: a name has one holder, and the
// next in line gets it when the holder's promise settles or `lose` ends its page.
import { vi } from 'vitest'

export function stubLocks() {
  const lines = new Map<string, (() => void)[]>()
  const next = (name: string) => {
    lines.get(name)!.shift()
    lines.get(name)![0]?.()
  }
  const request = (name: string, held: () => unknown) => new Promise<void>(resolve => {
    const line = lines.get(name) ?? []
    lines.set(name, line)
    line.push(() => void Promise.resolve().then(held).then(() => { resolve(); next(name) }))
    if (line.length === 1) line[0]()
  })
  vi.stubGlobal('navigator', { locks: { request } })
  return { names: () => [...lines.keys()], lose: next }
}
