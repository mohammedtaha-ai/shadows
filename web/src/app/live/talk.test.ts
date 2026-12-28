import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { Talk } from './talk'

beforeEach(() => { vi.useFakeTimers() })
afterEach(() => { vi.useRealTimers() })

it('writes each utterance whole and in the order they began', async () => {
  const written: string[] = []
  const talk = new Talk(async (_id, by, text) => { written.push(`${by}: ${text}`) }, vi.fn())
  talk.hear('1', 'person', 'Fix the ')
  talk.hear('2', 'voice', 'On it.')
  talk.over('2')
  talk.hear('1', 'person', 'login.')
  await vi.advanceTimersByTimeAsync(0)
  expect(written).toEqual([])
  talk.over('1')
  talk.hear('3', 'voice', 'Still wor')
  await talk.settle()
  expect(written).toEqual(['person: Fix the login.', 'voice: On it.', 'voice: Still wor'])
})

it('tries again with the same command, and says when words are lost', async () => {
  const asked: string[] = []
  const lost = vi.fn()
  let fails = 1
  const talk = new Talk(async id => { asked.push(id); if (fails-- > 0) throw new Error('away') }, lost)
  talk.hear('1', 'person', 'Hello')
  talk.over('1')
  await vi.advanceTimersByTimeAsync(1_000)
  expect(asked).toHaveLength(2)
  expect(new Set(asked).size).toBe(1)
  expect(lost).not.toHaveBeenCalled()
  fails = 9
  talk.hear('2', 'person', 'Gone')
  talk.over('2')
  await vi.advanceTimersByTimeAsync(20_000)
  expect(lost).toHaveBeenCalledOnce()
})
