// @vitest-environment happy-dom
//
// Pinning a conversation: a preference of this browser that asks nothing of the daemon.

import { act } from 'react'
import { afterEach, expect, it, vi } from 'vitest'
import { projectFixture, threadFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type TestApp, choose, startApp, until } from '@/test/test-app'

let app: TestApp | null = null
afterEach(() => {
  app?.unmount()
  app = null
  vi.unstubAllGlobals()
  localStorage.clear()
})

const other = { ...threadFixture, id: 't2', title: 'Another talk' }
const agent = { slug: 'work', name: 'Work', provider: 'main', default_model: 'large', deleted: false, created_at: 'now', updated_at: 'now' }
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

const MARKS = 'shadows.threads.marks'
const stored = (key: string) => JSON.parse(localStorage.getItem(key) ?? 'null') as unknown

it('pins kept by conversation alone are placed when their list is read, beside the ones already here', async () => {
  localStorage.setItem('shadows.sidebar.pinned', JSON.stringify([{ project: 'p1', thread: 't1' }]))
  localStorage.setItem(MARKS, JSON.stringify({ pinned: ['elsewhere', 't2', 't1'], archived: ['away'] }))
  app = await startApp('/projects/p1/threads/t1', routes())
  await until(() => linkIn(pinned(), 't2') !== null)
  expect(linkIn(pinned(), 't1')).not.toBeNull()
  expect(linkIn(own(), 't2')).toBeNull()
  expect(stored('shadows.sidebar.pinned')).toEqual([{ project: 'p1', thread: 't1' }, { project: 'p1', thread: 't2' }])
  // The one no list has shown yet still waits, and nothing else is lost with it.
  expect(stored(MARKS)).toEqual({ pinned: ['elsewhere'], archived: ['away'] })
  app.unmount()

  app = await startApp('/projects/p1/threads/t1', routes())
  await until(() => linkIn(pinned(), 't2') !== null && linkIn(pinned(), 't1') !== null)
  expect(stored(MARKS)).toEqual({ pinned: ['elsewhere'], archived: ['away'] })
})

it('a placed pin that is taken off does not come back after a reload', async () => {
  localStorage.setItem(MARKS, JSON.stringify({ pinned: ['t2'], archived: [] }))
  app = await startApp('/projects/p1/threads/t1', routes())
  await until(() => linkIn(pinned(), 't2') !== null)
  await choose(app, 'Conversation options: Another talk', 'Unpin')
  await until(() => pinned() === null && linkIn(own(), 't2') !== null)
  app.unmount()

  app = await startApp('/projects/p1/threads/t1', routes())
  await until(() => linkIn(own(), 't2') !== null)
  expect(pinned()).toBeNull()
  expect(stored('shadows.sidebar.pinned')).toEqual([])
})

it('putting a placed pin away unpins it for good and keeps the pins of other projects', async () => {
  localStorage.setItem(MARKS, JSON.stringify({ pinned: ['t2', 'elsewhere'], archived: ['away'] }))
  app = await startApp('/projects/p1/threads/t1', routes())
  await until(() => linkIn(pinned(), 't2') !== null)
  await choose(app, 'Conversation options: Another talk', 'Archive')
  await until(() => pinned() === null && app!.button('Archived (1)') !== undefined)
  expect(linkIn(own(), 't2')).toBeNull()
  expect(stored(MARKS)).toEqual({ archived: ['away', 't2'], pinned: ['elsewhere'] })
  app.unmount()

  app = await startApp('/projects/p1/threads/t1', routes())
  await until(() => app!.button('Archived (1)') !== undefined)
  expect(pinned()).toBeNull()
  await act(async () => app!.button('Archived (1)')!.click())
  await choose(app, 'Conversation options: Another talk', 'Take out of the archive')
  await until(() => linkIn(own(), 't2') !== null && app!.button('Archived (1)') === undefined)
  expect(pinned()).toBeNull()
  expect(stored(MARKS)).toEqual({ archived: ['away'], pinned: ['elsewhere'] })
})

it('a full storage keeps the unplaced pins where they are', async () => {
  localStorage.setItem(MARKS, JSON.stringify({ pinned: ['t2'], archived: [] }))
  // The whole store is stood in for: happy-dom binds its methods on first use, so a patched prototype goes unseen.
  const real = window.localStorage
  const refused: string[] = []
  vi.stubGlobal('localStorage', {
    getItem: (key: string) => real.getItem(key),
    removeItem: (key: string) => real.removeItem(key),
    setItem: (key: string, value: string) => {
      if (key === 'shadows.sidebar.pinned') { refused.push(value); throw new DOMException('full', 'QuotaExceededError') }
      real.setItem(key, value)
    },
  })
  app = await startApp('/projects/p1/threads/t1', routes())
  await until(() => linkIn(own(), 't1') !== null)
  expect(refused).not.toHaveLength(0)
  expect(stored(MARKS)).toEqual({ pinned: ['t2'], archived: [] })
})

it('a design conversation’s own mark waits, since it shows under its parent', async () => {
  const child = { ...other, agent_role: 'ui_ux', design_origin: 'linked', design_parent_thread_id: 't1', design_offer_id: 'offer' }
  localStorage.setItem(MARKS, JSON.stringify({ pinned: ['t2'], archived: [] }))
  app = await startApp('/projects/p1/threads/t1', { ...answers(), 'GET /api/projects/p1/threads': [threadFixture, child] })
  await until(() => app!.button(`Design conversations for ${threadFixture.title}`) !== undefined)
  expect(pinned()).toBeNull()
  expect(stored(MARKS)).toEqual({ pinned: ['t2'], archived: [] })
})

it('an agent’s conversation is placed with its agent, and shows in that workspace', async () => {
  localStorage.setItem(MARKS, JSON.stringify({ pinned: ['t2'], archived: [] }))
  const talk = { ...other, project_id: 'home', harness: 'aylul', profile: 'work' }
  const home = { ...projectFixture, id: 'home', assistant: true }
  app = await startApp('/aylul', { ...answers(),
    'GET /api/projects': [projectFixture, home],
    'GET /api/aylul/agents': { project_id: 'home', agents: [agent] },
    'GET /api/aylul/agents/work/threads': [talk],
  })
  await until(() => app!.button('Work') !== undefined)
  expect(stored(MARKS)).toEqual({ pinned: ['t2'], archived: [] })
  await act(async () => document.querySelector<HTMLButtonElement>('button[aria-controls="agent-work-section"]')!.click())
  await until(() => pinned()?.querySelector('a[href="/projects/home/threads/t2"]') != null)
  expect(stored('shadows.sidebar.pinned')).toEqual([{ project: 'home', thread: 't2', profile: 'work' }])
})

it('the focus follows a conversation into the archive and back out of it', async () => {
  app = await startApp('/projects/p1/threads/t1', routes())
  await until(() => linkIn(own(), 't2') !== null)
  await choose(app, 'Conversation options: Another talk', 'Archive')
  await until(() => app!.button('Archived (1)') !== undefined && document.activeElement === app!.button('Archived (1)'))
  const fold = app.button('Archived (1)')!
  expect(fold.getAttribute('aria-expanded')).toBe('false')
  await act(async () => fold.click())
  expect(document.getElementById(fold.getAttribute('aria-controls')!)?.getAttribute('aria-label')).toBe('Archived')
  await choose(app, 'Conversation options: Another talk', 'Take out of the archive')
  await until(() => linkIn(own(), 't2') !== null && document.activeElement === linkIn(own(), 't2'))
})
