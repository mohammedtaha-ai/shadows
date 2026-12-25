// @vitest-environment happy-dom
//
// A page that breaks, or an address with no page, is said in the page's language with a way on.

import { afterEach, expect, it, vi } from 'vitest'
import type { Person } from '@/api/person'
import { answers } from '@/test/fake-daemon'
import { type TestApp, startApp, until } from '@/test/test-app'

let app: TestApp | null = null
afterEach(() => {
  app?.unmount()
  app = null
  vi.restoreAllMocks()
})

const arabic: Person = { name: null, aylul_calls_me: null, language: 'ar', theme: 'system', updated_at: null }

it('says that a page broke and offers it again, with the sidebar still there', async () => {
  vi.spyOn(console, 'error').mockImplementation(() => {})
  const a = (app = await startApp('/projects/p1/state', { ...answers({ person: arabic }), 'GET /api/projects/p1/state': {} }, arabic))
  await until(() => a.button('تحميل الصفحة من جديد') !== undefined)
  expect(a.text()).toContain('تعذّر عرض هذه الصفحة')
  expect(a.text()).not.toContain('Something went wrong')
  // The program's own words stay at hand, folded.
  expect(document.querySelector('[role="alert"] details')?.hasAttribute('open')).toBe(false)
  expect(a.container.querySelector('#app-sidebar')).not.toBeNull()
})

it('says that an address leads nowhere, with a way to the start', async () => {
  const a = (app = await startApp('/no/such/place', answers({ person: arabic }), arabic))
  await until(() => a.text().includes('لا توجد صفحة على هذا العنوان'))
  expect(a.container.querySelector('main a[href="/"]')).not.toBeNull()
})
