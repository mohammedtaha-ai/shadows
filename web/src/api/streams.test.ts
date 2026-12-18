import { expect, it, vi } from 'vitest'
import { replaceSubscriptions, streamsUrl } from './streams'

it('keeps handles in JSON and acknowledges the replacement', async () => {
  const call = vi.spyOn(globalThis, 'fetch').mockResolvedValue(Response.json({ revision: 4 }))
  try {
    const body = { connection_id: 'private', revision: 4, subscriptions: [] }
    expect(await replaceSubscriptions(body, new AbortController().signal)).toEqual({ revision: 4 })
    const request = call.mock.calls[0][0] as Request
    expect(request.url).toBe(`${streamsUrl()}/subscriptions`)
    expect(request.method).toBe('PUT')
    expect(await request.json()).toEqual(body)
  } finally {
    call.mockRestore()
  }
})
