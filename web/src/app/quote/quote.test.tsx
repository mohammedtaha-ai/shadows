// @vitest-environment happy-dom
//
// Quoting a reply: what is sent, what a failed send keeps, and what cannot be quoted.

import { act } from 'react'
import { expect, it } from 'vitest'
import { start, ready, textarea, turnStarts } from '@/test/composer'
import { answers } from '@/test/fake-daemon'
import { type TestApp, typeInto, until } from '@/test/test-app'
import { withQuotes } from './wire'

it('writes each quote with its reply in order, and the person\'s words last', () => {
  expect(withQuotes([{ text: 'first line\n\nthird line', reply: 'no' }, { text: 'other', reply: '' }], 'go on'))
    .toBe('> first line\n>\n> third line\nno\n\n> other\n\ngo on')
})

const toolbar = () => document.querySelector('[role="toolbar"]')

async function select(app: TestApp, words: string) {
  const walker = document.createTreeWalker(app.container, NodeFilter.SHOW_TEXT)
  let node = walker.nextNode() as Text | null
  while (node !== null && !node.data.includes(words)) node = walker.nextNode() as Text | null
  const range = document.createRange()
  range.setStart(node!, node!.data.indexOf(words))
  range.setEnd(node!, node!.data.indexOf(words) + words.length)
  await act(async () => {
    window.getSelection()!.removeAllRanges()
    window.getSelection()!.addRange(range)
    document.dispatchEvent(new Event('selectionchange'))
    await new Promise(resolve => setTimeout(resolve, 50))
  })
}

it('quotes only a reply, and keeps the quote until a send is taken', async () => {
  const bodies: string[] = []
  let fail = true
  const app = await start('/projects/p1/threads/t1', {
    ...answers(),
    'POST /api/threads/t1/turns': async (request: Request) => {
      bodies.push(((await request.json()) as { prompt: string }).prompt)
      return fail ? Response.json({ code: 'INTERNAL', message: 'it broke' }, { status: 500 }) : Response.json({ operation_id: 'op1' }, { status: 202 })
    },
  })
  await until(ready(app))

  await select(app, 'hi')
  expect(toolbar()).toBeNull()

  await select(app, 'hello')
  expect(toolbar()).not.toBeNull()
  const button = (name: string) => [...document.querySelectorAll('button')].find(b => b.textContent === name || b.getAttribute('aria-label') === name)!
  act(() => button('Quote').click())
  act(() => button('Keep reply').click())
  const chips = () => app.container.querySelectorAll('[aria-label="Quoted words"] li').length
  expect(chips()).toBe(1)

  // The quote alone is enough to send.
  const send = () => act(() => app.button('Send')!.click())
  send()
  await until(() => app.text().includes('it broke'))
  expect(chips()).toBe(1)

  fail = false
  typeInto(textarea(app), 'and more')
  send()
  await until(() => chips() === 0)
  expect(bodies).toEqual(['> hello', '> hello\n\nand more'])
  expect(turnStarts(app)).toBe(2)
})

it('keeps an unsent message while the person is elsewhere, and drops one that is taken there', async () => {
  let take = () => {}
  const app = await start('/projects/p1/threads/t1', {
    ...answers(),
    'POST /api/threads/t1/turns': () => new Promise<Response>(resolve => {
      take = () => resolve(Response.json({ operation_id: 'op1' }, { status: 202 }))
    }),
  })
  const { router } = await import('@/router')
  const go = (to: '/projects' | '/projects/$projectId/threads/$threadId') =>
    act(async () => { await router.navigate({ to, params: { projectId: 'p1', threadId: 't1' } }) })
  await until(ready(app))
  await select(app, 'hello')
  act(() => [...document.querySelectorAll('button')].find(b => b.textContent === 'Quote')!.click())
  act(() => document.querySelector<HTMLButtonElement>('[aria-label="Keep reply"]')!.click())
  typeInto(textarea(app), 'half a thought')
  const kept = () => [app.container.querySelector('textarea')?.value, app.container.querySelectorAll('[aria-label="Quoted words"] li').length]

  await go('/projects')
  await go('/projects/$projectId/threads/$threadId')
  await until(() => app.container.querySelector('textarea') !== null)
  expect(kept()).toEqual(['half a thought', 1])

  await until(() => app.button('Send')?.disabled === false)
  act(() => app.button('Send')!.click())
  await until(() => turnStarts(app) === 1)
  await go('/projects')
  await act(async () => { take(); await new Promise(resolve => setTimeout(resolve, 50)) })
  await go('/projects/$projectId/threads/$threadId')
  await until(() => app.container.querySelector('textarea') !== null)
  expect(kept()).toEqual(['', 0])
})
