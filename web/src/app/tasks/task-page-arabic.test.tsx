// @vitest-environment happy-dom

import { act } from 'react'
import { afterAll, beforeAll, expect, it } from 'vitest'
import { tr } from '@/i18n'
import { startLanguage } from '@/i18n/language'
import { planFixture, planTask } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'

// The page reads its tab names as its module loads, so the language comes before it, as it does in the app.
beforeAll(async () => {
  localStorage.setItem('shadows.language', 'ar')
  await startLanguage()
})
afterAll(() => { localStorage.removeItem('shadows.language') })

it('a divided task opens in Arabic with its details and its own number', async () => {
  const { startApp, until } = await import('@/test/test-app')
  const part = 1_012_001
  const routes = answers({ plan: planFixture({ tasks: [planTask(part, 'The first part')] }) })
  // The fake daemon knows task 1: the part answers as it does.
  for (const [route, answer] of Object.entries(routes)) routes[route.replace('/tasks/1', `/tasks/${part}`)] = answer
  const app = await startApp(`/projects/p1/workflows/w1/versions/1/tasks/${part}`, routes)
  const panel = () => app.container.querySelector('[role="tabpanel"]')?.textContent ?? ''
  const tab = (name: string) => [...app.container.querySelectorAll<HTMLElement>('[role="tab"]')].find(at => at.textContent === name)
  await until(() => panel() !== '')
  expect(tab(tr('tasks.details'))?.getAttribute('aria-selected')).toBe('true')
  await act(async () => { tab(tr('tasks.report'))?.click() })
  await until(() => panel() !== '')
  expect(app.text()).toContain('T12.1')
  expect(app.text()).not.toContain(`T${part}`)
  app.unmount()
})
