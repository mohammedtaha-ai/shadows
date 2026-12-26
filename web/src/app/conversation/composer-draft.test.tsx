// @vitest-environment happy-dom
import { act } from 'react'
import { expect, it, vi } from 'vitest'
import { answers } from '@/test/fake-daemon'
import { composer, start, ready, textarea, turnStarts } from '@/test/composer'
import { typeInto, until } from '@/test/test-app'

// Talk's ear: the test says the words itself.
const talk = vi.hoisted(() => ({ say: (_words: string) => true as boolean }))
vi.mock('../voice/use-talk', () => ({
  useTalk: (_reply: unknown, say: (words: string) => boolean) => {
    talk.say = say
    return { phase: 'off', start() {}, stop() {}, error: null }
  },
}))

it('takes from the box only what was sent: not for spoken words, not what was typed meanwhile', async () => {
  // After the first turn starts, the next message waits in the queue.
  const answer: ((response: Response) => void)[] = []
  const held = () => new Promise<Response>(resolve => { answer.push(resolve) })
  await start('/projects/p1/threads/t1', {
    ...answers(),
    'POST /api/threads/t1/turns': held,
    'POST /api/threads/t1/queue': held,
  })
  const app = composer.open!
  const taken = () => act(async () => { answer.at(-1)!(Response.json({ operation_id: 'op1' }, { status: 202 })) })
  await until(ready(app))
  typeInto(textarea(app), 'half a thought')
  act(() => { talk.say('what was said') })
  await until(() => answer.length === 1)
  await taken()
  expect(turnStarts(app)).toBe(1)
  expect(textarea(app).value).toBe('half a thought')

  const press = () => textarea(app).dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }))
  await act(async () => { await new Promise(resolve => setTimeout(resolve, 20)) })
  act(() => { press() })
  await until(() => answer.length === 2)
  typeInto(textarea(app), 'half a thought and more')
  await act(async () => { answer.at(-1)!(Response.json({ id: 'm1' }, { status: 202 })) })
  await until(() => textarea(app).value === 'and more')
})
