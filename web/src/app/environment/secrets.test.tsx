// @vitest-environment happy-dom
import { afterEach, expect, it } from 'vitest'
import { answers, noEnvironment } from '@/test/fake-daemon'
import { startApp, type TestApp, until } from '@/test/test-app'

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined })

it('says which secret cannot be read, and which are too short to be hidden', async () => {
  const at = '2026-12-01T10:00:00Z'
  app = await startApp('/projects/p1/settings?section=environment', {
    ...answers(),
    'GET /api/projects/p1/environment': {
      ...noEnvironment, unreadable_secrets: ['OLD_KEY'],
      secrets: [{ name: 'OLD_KEY', updated_at: at }, { name: 'PORT', updated_at: at }],
    },
  })
  const row = (name: string) => [...document.querySelectorAll('li')].find(li => li.textContent!.includes(name))
  await until(() => row('OLD_KEY') !== undefined)
  expect(row('OLD_KEY')!.querySelector('[role="alert"]')!.textContent).toContain('Cannot be read any more')
  expect(row('PORT')!.querySelector('[role="alert"]')).toBeNull()
  expect(app.text()).toContain('16 characters or more')
})
