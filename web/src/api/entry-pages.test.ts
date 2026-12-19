import { afterEach, expect, it, vi } from 'vitest'
import { readEntryPage, readProjectedEntry } from './entry-pages'

afterEach(() => vi.restoreAllMocks())

it('reads a page with a default limit and a projected entry by id', async () => {
  const call = vi.spyOn(globalThis, 'fetch')
    .mockResolvedValueOnce(Response.json({ items: [], has_older: false, has_newer: false }))
    .mockResolvedValueOnce(Response.json({ id: 'e1', ordinal: 1 }))
  await readEntryPage('t', { after: 4 }, new AbortController().signal)
  await readProjectedEntry('t', 'e1', new AbortController().signal)
  const urls = call.mock.calls.map(([request]) => new URL((request as Request).url))
  expect(urls[0].pathname).toBe('/api/threads/t/entries/page')
  expect(urls[0].searchParams.get('after')).toBe('4')
  expect(urls[0].searchParams.get('limit')).toBe('200')
  expect(urls[1].pathname).toBe('/api/threads/t/entries/e1')
})
