// @vitest-environment happy-dom

import { createMemoryHistory, createRootRoute, createRoute, createRouter, RouterProvider } from '@tanstack/react-router'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, it } from 'vitest'
import type { AttemptNotice, TaskConflict } from '@/api/runs'
import { entryOfKind } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { startApp, until } from '@/test/test-app'
import { ConflictNotice } from './conflict-notice'

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
afterEach(() => { document.body.innerHTML = '' })

const conflict: TaskConflict = {
  attempt_id: 'a9', project_id: 'p1', workflow_id: 'w1', version: 2, task: 3, expected: 'one', observed: 'two',
  evidence: [{ path: 'a.rs', line: 4, summary: 'why' }, { path: 'b.rs', line: null, summary: 'no line' }],
  attempt_state: 'running', scope_held: true, delivery: 'pending', created_at: '2026-11-14T10:00:00Z',
}

async function draw(value: TaskConflict): Promise<HTMLElement> {
  const root = createRootRoute({ component: () => <ConflictNotice conflict={value} attemptId="a9" answerable={false} /> })
  const task = createRoute({ getParentRoute: () => root, path: '/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task' })
  const router = createRouter({ routeTree: root.addChildren([task]), history: createMemoryHistory({ initialEntries: ['/'] }) })
  const host = document.createElement('div')
  document.body.append(host)
  await act(async () => createRoot(host).render(<RouterProvider router={router} />))
  return host
}

it('conflict_notice_keeps_executor_attribution', async () => {
  const host = await draw(conflict)
  const text = host.textContent
  expect(text).toContain("Executor")
  expect(text).toContain('T3')
  expect(text).toContain('one')
  expect(text).toContain('two')
  expect(text).toContain('a.rs:4')
  expect(text).toContain('b.rs')
  expect(text).toContain('The Planner decides')
  // Without a message box there is nothing to press.
  expect(host.querySelector('button, input')).toBeNull()
})

it('conflict_notice_links_to_the_attempt_in_its_report', async () => {
  const host = await draw(conflict)
  const link = host.querySelector('a')!
  expect(link.getAttribute('href')).toBe('/projects/p1/workflows/w1/versions/2/tasks/3#attempt-a9')
})

it('one_press_puts_the_caret_in_the_message_box_with_the_conflict_named_and_sends_nothing', async () => {
  const card: AttemptNotice = { workflow_id: 'w1', version: 2, task: 3, title: 'Login', attempt: 1, attempt_id: 'a9', model: 'sonnet',
    outcome: 'stopped', commit: null, report: null, reason: null, last_addition: false, conflict }
  const app = await startApp('/projects/p1/threads/t1', answers({ entries: [{ ...entryOfKind('n1', 'UserMessage', 'x'),
    author: { kind: 'Executor', id: 'thread-x' }, card: { ...card } }] }))
  try {
    const summary = () => [...document.querySelectorAll('button')].find(button => button.textContent.includes('Received a notice'))
    await until(() => summary() !== undefined)
    await act(async () => summary()?.click())
    await until(() => app.button('Write to the Planner about it') !== undefined)
    const box = () => document.querySelector<HTMLTextAreaElement>('[data-composer-input] textarea')!
    await act(async () => app.button('Write to the Planner about it')?.click())
    await until(() => box().value !== '')
    const once = box().value
    expect(once).toContain('T3')
    expect(document.activeElement).toBe(box())
    // A second press names it no second time.
    await act(async () => app.button('Write to the Planner about it')?.click())
    expect(box().value).toBe(once)
    expect(app.calls.filter(call => call === 'POST /api/threads/t1/turns' || call === 'POST /api/threads/t1/queue')).toEqual([])
  } finally { app.unmount() }
})
