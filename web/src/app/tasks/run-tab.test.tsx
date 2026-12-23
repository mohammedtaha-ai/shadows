// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { Attempt } from '@/api/runs'
import { entryOfKind, runningOperation, toolCardEntry, toolCardFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type Answer, type TestApp, startApp, until } from '@/test/test-app'

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined })

const attempt: Attempt = {
  id: 'a1', saved: null, project_id: 'p1', workflow_id: 'w1', version: 1, task: 1, number: 1, thread_id: 't1',
  operation_id: 'op1', harness: 'claude-code', model: 'fake-large', effort: 'high',
  state: 'running', started_at: '2026-11-08T10:00:00Z', ended_at: null, commit: null,
  reason: null, report: null, addition: null, origin: 'start',
}

async function open(harness = 'claude-code', showHistory = false, overrides: Record<string, Answer> = {}) {
  const routes = answers({ taskRun: {
    task: 1, author_waiting: false, done: false, done_at: null, done_reason: null,
    latest: { ...attempt, harness }, needs: [], executor: null,
    start: { allowed: false, code: 'task_busy', reason: 'Running' },
  } })
  routes['GET /api/threads/t1/operations'] = [runningOperation()]
  routes['GET /api/threads/t1/entries'] = showHistory ? [toolCardEntry('old', 'Bash', toolCardFixture({
    tool: 'Bash', kind: 'execute', target: 'git status --short',
  }))] : []
  const a = (app = await startApp('/projects/p1/workflows/w1/versions/1/tasks/1', { ...routes, ...overrides }))
  await until(() => a.button('Run') !== undefined)
  await act(async () => a.button('Run')?.click())
  const source = a.sources.find((item) => item.param('thread_id') === 't1')!
  await act(async () => source.caughtUp(0))
  return { a, source }
}

it('draws a recorded tool call as its command card', async () => {
  const { a } = await open('claude-code', true)
  await until(() => a.text().includes('git status --short'))
  expect(a.text()).not.toContain('ToolCall: Bash')
})

it('shows a live tool call before its entry exists', async () => {
  const { a, source } = await open()
  await act(async () => source.emit('tool', JSON.stringify({
    op: 'op1', id: 'live', kind: 'execute', title: 'Bash', tool: 'Bash',
    target: 'git diff --stat', status: 'in_progress', started_at: '2026-11-08T10:00:00Z',
  })))
  await until(() => a.text().includes('git diff --stat'))
})

it('offers no composer or fork', async () => {
  const { a } = await open('claude-code', true)
  const panel = a.container.querySelector('[role="tabpanel"]')!
  expect(panel.querySelector('textarea, [contenteditable="true"]')).toBeNull()
  expect(a.buttons('Fork')).toHaveLength(0)
})

it('uses the attempt’s harness', async () => {
  const { a } = await open('codex')
  expect(a.container.querySelector('[role="tabpanel"]')?.textContent).toContain('CLIcodex')
})

it('shows a permission request without offering to answer it', async () => {
  const options = [{ option_id: 'allow', name: 'Allow once', kind: 'allow_once' }]
  const { a } = await open('claude-code', false, {
    'GET /api/threads/t1/entries': [{ ...entryOfKind('permission', 'PermissionAsked', 'Run guarded command'),
      card: { request_id: 'r1', options } }],
    'GET /api/aylul/permissions': [{ request_id: 'r1', thread_id: 't1', agent: 'Executor',
      title: 'Run guarded command', options, asked_at: '2026-12-07T10:00:00Z' }],
  })
  await until(() => a.text().includes('Run guarded command'))
  expect(a.calls).not.toContain('GET /api/aylul/permissions')
  expect(a.button('Allow once')).toBeUndefined()
})
