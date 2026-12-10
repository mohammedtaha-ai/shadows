// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { answers } from '@/test/fake-daemon'
import { startApp, type TestApp, until } from '@/test/test-app'

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined })

async function openConversation() {
  const view = (app = await startApp('/projects/p1/threads/t1', answers()))
  await until(() => view.container.querySelector('h1') !== null)
  return view
}

async function click(view: TestApp, label: string) {
  const button = view.button(label)
  expect(button, label).toBeDefined()
  await act(async () => button!.click())
}

it('opens the launcher and remembers a tab across collapse', async () => {
  const view = await openConversation()
  expect(view.button('Side panel')?.getAttribute('aria-expanded')).toBe('false')
  await click(view, 'Side panel')
  expect(view.container.querySelector('[aria-label="Available side panel tools"]')).not.toBeNull()
  await click(view, 'Plans')
  await click(view, 'Close side panel')
  await click(view, 'Side panel')
  expect(view.container.querySelector('[role="tab"][aria-selected="true"]')?.textContent?.trim()).toBe('Plans')
  await click(view, 'Close Plans tab')
  expect(view.container.querySelector('[aria-label="Available side panel tools"]')).not.toBeNull()
})
