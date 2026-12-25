// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, expect, it, vi } from 'vitest'
import { answers } from '@/test/fake-daemon'
import { FakeResizeObserver, resize } from '@/test/fake-resize-observer'
import { runningOperation, toolCardEntry, toolCardFixture } from '@/test/contract-fixtures'
import { startApp, type TestApp, until } from '@/test/test-app'

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined; localStorage.clear() })

async function openConversation() {
  const view = (app = await startApp('/projects/p1/threads/t1', answers()))
  await until(() => view.container.querySelector('h1') !== null)
  return view
}

async function click(view: TestApp, label: string) {
  // The sidebar comes first in the page and may use the same word.
  const button = view.buttons(label).at(-1)
  expect(button, label).toBeDefined()
  await act(async () => button!.click())
}

it('opens the launcher and remembers a tab across collapse', async () => {
  const view = await openConversation()
  const toggle = view.button('Side panel')
  expect(toggle?.getAttribute('aria-expanded')).toBe('false')
  expect(toggle?.textContent?.trim()).toBe('')
  await click(view, 'Side panel')
  expect(view.container.querySelector('[aria-label="Available side panels"]')).not.toBeNull()
  await click(view, 'Plan')
  await click(view, 'Close side panel')
  await click(view, 'Side panel')
  expect(view.container.querySelector('[role="tab"][aria-selected="true"]')?.textContent?.trim()).toBe('Plan')
  await click(view, 'Close Plan tab')
  expect(view.container.querySelector('[aria-label="Available side panels"]')).not.toBeNull()
})

it('each session keeps its own panels, on a conversation and on the project’s other pages', async () => {
  const view = await openConversation()
  await click(view, 'Side panel')
  await click(view, 'Mockups')
  view.unmount()
  app = await startApp('/projects/p1/workspace', answers())
  await until(() => app!.button('Side panel') !== undefined)
  expect(app.button('Side panel')?.getAttribute('aria-expanded')).toBe('false')
  await click(app, 'Side panel')
  expect(app.button('Details')).toBeUndefined()
  app.unmount()
  app = await startApp('/projects/p1/threads/t1', answers())
  await until(() => app!.container.querySelector('[role="tab"][aria-selected="true"]')?.textContent?.trim() === 'Mockups')
})

it('resizes with pointer and keyboard and restores the desktop width after a narrow view', async () => {
  vi.stubGlobal('ResizeObserver', FakeResizeObserver)
  const view = await openConversation()
  await click(view, 'Side panel')
  const layout = view.container.querySelector('[data-shell-body]')!
  const separator = () => view.container.querySelector('[role="separator"][aria-label="Resize side panel"]')
  const width = () => separator()?.getAttribute('aria-valuenow')
  const pointer = (type: string, clientX: number) => separator()?.dispatchEvent(
    new PointerEvent(type, { bubbles: true, isPrimary: true, pointerId: 1, clientX }),
  )
  const key = (value: string) => separator()?.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, key: value }))

  await act(async () => resize(layout, 1000, 620))
  expect(width()).toBe('420')
  await act(async () => pointer('pointerdown', 540))
  await act(async () => pointer('pointermove', 460))
  expect(width()).toBe('500')
  await act(async () => pointer('pointerup', 460))
  await act(async () => pointer('pointermove', 400))
  expect(width()).toBe('500')
  await act(async () => pointer('pointerdown', 460))
  await act(async () => pointer('pointercancel', 460))
  await act(async () => pointer('pointermove', 400))
  expect(width()).toBe('500')
  await act(async () => key('End'))
  expect(width()).toBe('580')
  await act(async () => key('Home'))
  expect(width()).toBe('320')
  await act(async () => key('ArrowLeft'))
  expect(width()).toBe('344')
  await act(async () => key('End'))

  // Too narrow for two panes: the panel steps aside, and covers the page only when asked for.
  await act(async () => resize(layout, 735, 620))
  expect(view.container.querySelector('aside[aria-label="Side panel"]')).toBeNull()
  await click(view, 'Side panel')
  expect(separator()).toBeNull()
  expect(view.container.querySelector('main')?.hidden).toBe(true)
  await click(view, 'Close side panel')
  await until(() => document.activeElement === view.button('Side panel'))
  await act(async () => resize(layout, 1000, 620))
  expect(width()).toBe('580')
})

it('keeps the selected executor thread when a newer attempt appears', async () => {
  const first = {
    id: 'a1', workflow_id: 'w1', version: 1, task: 2, number: 1, thread_id: 'executor-a1',
    state: 'running', harness: 'claude-code', model: 'fake-large', effort: 'high',
    started_at: '2026-12-10T00:00:00Z', ended_at: null,
    plan_title: 'Router Onboarding', task_title: 'Router checks',
  }
  const second = { ...first, id: 'a2', number: 2, thread_id: 'executor-a2' }
  let executions = [first]
  const route = 'GET /api/projects/p1/executions'
  const routes = answers()
  routes[route] = () => Response.json(executions)
  routes['GET /api/threads/executor-a1/operations'] = [runningOperation()]
  routes['GET /api/threads/executor-a1/entries'] = [toolCardEntry('tool', 'Bash', toolCardFixture({
    tool: 'Bash', kind: 'execute', target: 'git diff --stat',
  }))]
  const view = app = await startApp('/projects/p1/threads/t1', routes)
  await until(() => view.button('Side panel') !== undefined)
  const project = view.sources.find(source => source.url.includes('/projects/p1/events'))!
  await act(async () => project.caughtUp(0))

  await click(view, 'Side panel')
  await click(view, 'Executors')
  await until(() => view.button('T2 · Router checks · Attempt 1 · Working') !== undefined)
  await click(view, 'T2 · Router checks · Attempt 1 · Working')
  await until(() => view.sources.some(source => source.param('thread_id') === 'executor-a1'))
  await act(async () => view.sources.find(source => source.param('thread_id') === 'executor-a1')?.caughtUp(0))
  await until(() => view.text().includes('git diff --stat'))
  expect(view.container.querySelector('[role="tabpanel"] textarea')).toBeNull()

  await click(view, 'Stop executor')
  await until(() => document.querySelector('[role="dialog"]')?.textContent?.includes('Stop T2?') === true)
  const keep = [...document.querySelectorAll<HTMLButtonElement>('[role="dialog"] button')].find(b => b.textContent === 'Keep running')
  await act(async () => keep!.click())
  expect(view.calls.some(c => c.endsWith('/stop'))).toBe(false)
  executions = [second]
  const reads = view.calls.filter(call => call === route).length
  await act(async () => project.durable(1, 'TaskProgressChanged', null, { project_id: 'p1', workflow_id: 'w1', version: 1, task: 2 }))
  await until(() => view.calls.filter(call => call === route).length > reads)
  expect(view.text()).toContain('git diff --stat')
  expect(view.sources.some(source => source.param('thread_id') === 'executor-a2')).toBe(false)
  expect(view.calls.some(call => /\/tasks\/\d+\/attempts$/.test(call))).toBe(false)
  await click(view, 'Back to executions')
  await until(() => view.button('T2 · Router checks · Attempt 2 · Working') !== undefined)
})

it('Ctrl+Alt+B moves the side panel alone, and Ctrl+B the sidebar alone', async () => {
  const view = (app = await startApp('/projects/p1/new', answers()))
  await until(() => view.button('Side panel') !== undefined)
  const panel = () => view.button('Side panel')?.getAttribute('aria-expanded') === 'true' || view.button('Close side panel') !== undefined
  const sidebar = () => view.container.querySelector('#app-sidebar') !== null
  const press = (altKey: boolean) => act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'b', code: 'KeyB', ctrlKey: true, altKey })) })
  expect([panel(), sidebar()]).toEqual([false, true])
  press(true)
  await until(panel)
  expect(sidebar()).toBe(true)
  press(false)
  await until(() => !sidebar())
  expect(panel()).toBe(true)
})
