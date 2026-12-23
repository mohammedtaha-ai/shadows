// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it, vi } from 'vitest'
import { type Attempt, type TaskRun, invalidateAttemptReads } from '@/api/runs'
import { answers } from '@/test/fake-daemon'
import { startApp, type TestApp, until } from '@/test/test-app'

let app: TestApp | undefined
afterEach(() => { vi.useRealTimers(); app?.unmount(); app = undefined })

const route = 'GET /api/attempts/a1/changes'
const sample = {
  source: 'folder', writes: ['web/**'], more: 0,
  declared: [{ path: 'web/edit', action: 'modify' }, { path: 'web/later', action: 'create' }],
  files: [
    { path: 'web/edit', change: 'modified', declared: true },
    { path: 'web/add', change: 'added', declared: false },
    { path: 'web/remove', change: 'deleted', declared: false },
  ],
}

async function open(state: Attempt['state'], data: object, saved: Attempt['saved'] = null) {
  const latest: Attempt = {
    id: 'a1', project_id: 'p1', workflow_id: 'w1', version: 1, task: 1, number: 1, thread_id: 't1',
    operation_id: null, harness: 'claude-code', model: 'fake-large', effort: null, saved,
    state, started_at: 'now', ended_at: null, commit: state === 'committed' ? 'deadbeef' : null,
    reason: null, report: null, addition: null, origin: 'start',
  }
  const taskRun: TaskRun = { task: 1, author_waiting: false, confirmation: null, done: false,
    done_at: null, done_reason: null, latest, needs: [], executor: null,
    start: { allowed: false, code: 'task_busy', reason: 'Running', clash: [] } }
  const routes = answers({ taskRun, attempts: [latest] })
  routes[route] = data
  const view = (app = await startApp('/projects/p1/workflows/w1/versions/1/tasks/1', routes))
  await until(() => view.button('Run') !== undefined)
  expect(view.calls).not.toContain(route)
  const tab = saved ? view.button('Attempt 1 · Saved: 1 file') : view.button('Run')
  expect(tab).toBeDefined()
  await act(async () => tab!.click())
  await until(() => view.text().includes('web/**'))
  return view
}

it('shows the scope, changed paths, missing declarations and pending files', async () => {
  const view = await open('running', sample)
  for (const word of ['In the project folder now', 'Modified', 'New', 'Deleted', 'web/edit', 'web/add',
    'web/remove', 'Not started', 'web/later', "Not in the task's contract"]) expect(view.text()).toContain(word)
  expect(view.text().split('web/edit')).toHaveLength(2)
  await act(async () => invalidateAttemptReads(view.queryClient, 'a1'))
  await until(() => view.calls.filter(c => c === route).length === 2)
})

it('opens a save directly and marks a leftover that changed', async () => {
  const view = await open('stopped', { ...sample, source: 'saved',
    files: [{ ...sample.files[0], state: 'kept', changed_since: true }] },
    { files: [{ path: 'web/edit', state: 'kept' }], saved_at: 'now', restored_at: null, skipped: false })
  expect(view.text()).toContain('Changed since, source unknown')
  expect(view.text()).toContain('Not changed')
})

it.each([
  ['commit', 'In commit deadbeef'], ['left', 'Left in the folder: saving failed'], ['none', 'No changes recorded'],
])('shows %s evidence without polling an ended attempt', async (source, label) => {
  const view = await open(source === 'commit' ? 'committed' : 'failed', { ...sample, source, files: [] })
  expect(view.text()).toContain(label)
  expect(view.text()).toContain('Not changed')
  vi.useFakeTimers()
  await act(async () => { await vi.advanceTimersByTimeAsync(11000) })
  expect(view.calls.filter(c => c === route)).toHaveLength(1)
})

it('polls an empty running attempt only while the Run tab is open', async () => {
  const view = await open('running', { ...sample, files: [], declared: [] })
  expect(view.text()).toContain('No changes yet')
  vi.useFakeTimers()
  await act(async () => { invalidateAttemptReads(view.queryClient, 'a1') })
  const count = () => view.calls.filter(c => c === route).length
  const initial = count()
  await act(async () => { await vi.advanceTimersByTimeAsync(10000) })
  expect(count()).toBe(initial + 1)
  await act(async () => view.button('Details')!.click())
  await act(async () => { await vi.advanceTimersByTimeAsync(11000) })
  expect(count()).toBe(initial + 1)
})
