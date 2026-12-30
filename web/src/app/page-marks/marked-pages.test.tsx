// @vitest-environment happy-dom
//
// A sent mark as the conversation draws it, over the fake daemon.

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { PageMark } from '@/desktop'
import { userEntry } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type TestApp, startApp, until } from '@/test/test-app'
import { describePages } from './describe'

const mark: PageMark = {
  id: 1, kind: 'element', comment: 'Make the button bigger', selector: 'main > form #send', tag: 'button', role: 'button', name: 'Send money',
  words: '', found: true, seen: true, area: { x: 10, y: 20, width: 90, height: 30 }, component: null,
}

let app: TestApp | null = null
afterEach(() => {
  app?.unmount()
  app = null
})

it('shows the words and the comment, keeps the selector under Details, and draws the page picture once', async () => {
  const body = `Please fix it\n\n${describePages([{ url: 'http://localhost:5173/login', title: 'Sign in', marks: [mark] }])}`
  const attachments = [{ id: 'i1', name: 'page.png', media_type: 'image/png', byte_len: 1 }]
  const a = (app = await startApp('/projects/p1/threads/t1', answers({ entries: [{ ...userEntry('e1', body), attachments }] })))
  await until(() => a.text().includes('Make the button bigger'))
  expect(a.text()).toContain('Please fix it')
  expect(a.text()).not.toContain('#send')
  const pictures = a.container.querySelectorAll('img[src*="/attachments/i1"]')
  expect(pictures).toHaveLength(1)
  expect(pictures[0]!.getAttribute('alt')).toBe('Sign in')
  act(() => a.button('Details')!.click())
  expect(a.text()).toContain('main > form #send')
})
