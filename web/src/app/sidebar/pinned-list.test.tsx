// @vitest-environment happy-dom
//
// Pinning a conversation: a preference of this browser that asks nothing of the daemon.

import { afterEach, expect, it } from 'vitest'
import { threadFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type TestApp, choose, startApp, until } from '@/test/test-app'

let app: TestApp | null = null
afterEach(() => {
  app?.unmount()
  app = null
  localStorage.clear()
})

const other = { ...threadFixture, id: 't2', title: 'Another talk' }
const routes = () => ({ ...answers(), 'GET /api/projects/p1/threads': [threadFixture, other] })
const pinned = () => document.querySelector('#pinned-section')
const linkIn = (host: Element | null, id: string) => host?.querySelector(`a[href="/projects/p1/threads/${id}"]`) ?? null
const own = () => document.querySelector('#project-p1-section')

it('a pinned conversation moves to the Pinned group, stays after a reload, and goes back', async () => {
  app = await startApp('/projects/p1/threads/t1', routes())
  await until(() => linkIn(own(), 't2') !== null)
  expect(pinned()).toBeNull()

  await choose(app, 'Conversation options: Another talk', 'Pin')
  await until(() => linkIn(pinned(), 't2') !== null)
  expect(linkIn(own(), 't2')).toBeNull()
  expect(linkIn(own(), 't1')).not.toBeNull()
  expect(app.calls.filter(call => !call.startsWith('GET ') && !call.endsWith('/session'))).toEqual([])
  app.unmount()

  app = await startApp('/projects/p1/threads/t1', routes())
  await until(() => linkIn(pinned(), 't2') !== null)
  await until(() => linkIn(own(), 't1') !== null)
  await choose(app, 'Conversation options: Another talk', 'Unpin')
  await until(() => pinned() === null && linkIn(own(), 't2') !== null)
})

it('a pin whose conversation is gone shows no group', async () => {
  localStorage.setItem('shadows.sidebar.pinned', JSON.stringify([{ project: 'p1', thread: 'gone' }]))
  app = await startApp('/projects/p1/threads/t1', routes())
  await until(() => linkIn(own(), 't2') !== null)
  expect(pinned()).toBeNull()
})

it('stored text that is no list of pins reads as none', async () => {
  localStorage.setItem('shadows.sidebar.pinned', '{"project":1')
  app = await startApp('/projects/p1/threads/t1', routes())
  await until(() => linkIn(own(), 't2') !== null)
  expect(pinned()).toBeNull()
})
