// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it, vi } from 'vitest'
import type { Person } from '@/api/person'
import type { StandingPermission } from '@/api/standing-permissions'
import { answers } from '@/test/fake-daemon'
import { startApp, type TestApp, until } from '@/test/test-app'

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined; vi.restoreAllMocks() })

const LIST = 'GET /api/harnesses/permissions'
const tests: StandingPermission = {
  id: 'rule-1', scope: 'project', project_id: 'p1', allows: 'rule', text: 'Bash(cargo test:*)',
  since: '2026-12-01T10:00:00Z', withdraw: 'here',
}
const session: StandingPermission = {
  id: 'answer-1', scope: 'session', project_id: 'p1', thread_id: 't1', allows: 'answer', text: 'Allow for this session',
  asked: 'Run npm install', withdraw: 'here',
}
const shared: StandingPermission = {
  id: 'rule-2', scope: 'project', project_id: 'p1', allows: 'folder', text: 'C:\\shared', withdraw: 'with_repository_settings',
}
const elsewhere: StandingPermission = { ...tests, id: 'rule-3', project_id: 'p2', text: 'WebSearch' }

async function open(url: string, permissions: StandingPermission[], given: { unread?: object[]; person?: Person } = {}) {
  let held = permissions
  app = await startApp(url, {
    ...answers({ person: given.person }),
    [LIST]: () => Response.json({ permissions: held, unread: given.unread ?? [] }),
    'DELETE /api/harnesses/permissions/rule-1': () => {
      held = held.filter(one => one.id !== 'rule-1')
      return new Response(null, { status: 204 })
    },
  }, given.person)
  return app
}
const row = (text: string) => [...document.querySelectorAll('li')].find(item => item.textContent?.includes(text))
/** What a person reads: the marks that keep a command left to right are not on the page. */
const plain = (element: Element | undefined) => element?.textContent?.replace(/[\u2066-\u2069]/g, '')

it('says what is allowed with where it holds and since when', async () => {
  await open('/?settings=permissions', [tests, session, shared])
  await until(() => row('cargo test') !== undefined)
  expect(plain(row('cargo test'))).toContain('Commands that start with cargo test')
  expect(plain(row('cargo test'))).toMatch(/Since .*2026/)
  // Its age is not known, and it holds in that conversation only.
  expect(plain(row('npm install'))).toContain('Its age is not known')
  expect(row('npm install')!.querySelector('a')!.getAttribute('href')).toContain('/projects/p1/threads/t1')
  // One the project's own files carry goes with them, so it has no button here.
  expect(plain(row('C:\\shared'))).toContain('It goes when you refuse those settings')
  expect(row('C:\\shared')!.querySelector('button')).toBeNull()
})

it('withdraws one and says when open conversations follow', async () => {
  const page = await open('/?settings=permissions', [tests, session])
  await until(() => row('cargo test') !== undefined)
  act(() => row('cargo test')!.querySelector('button')!.click())
  await until(() => row('cargo test') === undefined)
  expect(page.urls.filter(url => url.startsWith('DELETE'))).toEqual([expect.stringMatching(/^DELETE \/api\/harnesses\/permissions\/rule-1\?command_id=.+/)])
  expect(page.text()).toContain('Open conversations ask about it again within seconds')
  expect(row('npm install')).toBeDefined()
})

it('names a place whose list could not be read', async () => {
  const page = await open('/?settings=permissions', [], { unread: [{ project_id: 'p1', folder: 'C:\\work\\one', problem: 'not_json' }] })
  await until(() => page.text().includes('C:\\work\\one'))
  expect(document.querySelector('[role="dialog"] [role="alert"]')?.textContent).toContain('is not valid JSON')
  expect(page.text()).not.toContain('You have allowed nothing for good')
})

it('shows one project its own only, in Arabic', async () => {
  await open('/projects/p1/settings?section=permissions', [tests, elsewhere],
    { person: { name: null, aylul_calls_me: null, language: 'ar', theme: 'system', updated_at: null } })
  await until(() => row('cargo test') !== undefined)
  expect(plain(row('cargo test'))).toContain('الأوامر التي تبدأ بـ cargo test')
  expect(row('WebSearch')).toBeUndefined()
  expect(row('البحث في الويب')).toBeUndefined()
})
