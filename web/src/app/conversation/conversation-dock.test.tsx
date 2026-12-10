// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, expect, it, vi } from 'vitest'
import { answers } from '@/test/fake-daemon'
import { FakeResizeObserver, resize } from '@/test/fake-resize-observer'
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

it('resizes with pointer and keyboard and restores the desktop width after a narrow view', async () => {
  vi.stubGlobal('ResizeObserver', FakeResizeObserver)
  const view = await openConversation()
  await click(view, 'Side panel')
  const layout = view.container.querySelector('[aria-label="Conversation side panel"]')!.parentElement!
  const separator = () => view.container.querySelector('[role="separator"][aria-label="Resize side panel"]')
  const width = () => separator()?.getAttribute('aria-valuenow')
  const pointer = (type: string, clientX: number) => separator()?.dispatchEvent(
    new PointerEvent(type, { bubbles: true, isPrimary: true, pointerId: 1, clientX }),
  )
  const key = (value: string) => separator()?.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, key: value }))

  await act(async () => resize(layout, 1000, 620))
  expect(width()).toBe('460')
  await act(async () => pointer('pointerdown', 540))
  await act(async () => pointer('pointermove', 460))
  expect(width()).toBe('540')
  await act(async () => pointer('pointerup', 460))
  await act(async () => pointer('pointermove', 400))
  expect(width()).toBe('540')
  await act(async () => pointer('pointerdown', 460))
  await act(async () => pointer('pointercancel', 460))
  await act(async () => pointer('pointermove', 400))
  expect(width()).toBe('540')
  await act(async () => key('End'))
  expect(width()).toBe('632')
  await act(async () => key('Home'))
  expect(width()).toBe('320')
  await act(async () => key('ArrowLeft'))
  expect(width()).toBe('344')
  await act(async () => key('End'))

  await act(async () => resize(layout, 735, 620))
  expect(separator()).toBeNull()
  await click(view, 'Close side panel')
  expect(document.activeElement).toBe(view.button('Side panel'))
  await click(view, 'Side panel')
  await act(async () => resize(layout, 1000, 620))
  expect(width()).toBe('632')
})
