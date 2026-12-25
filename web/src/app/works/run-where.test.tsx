// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { startApp, type TestApp, until } from '@/test/test-app'
import { attemptOfWork, workAnswers } from '@/test/work-fixtures'

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined; localStorage.clear() })

const row = {
  id: 'a1', workflow_id: 'w1', version: 1, task: 1, number: 1, thread_id: 't2', state: 'running', harness: 'codex', model: 'fake-large',
  effort: null, started_at: '2026-12-24T10:00:00Z', ended_at: null, plan_title: 'Orders', task_title: 'Save the order',
}
const open = async (attempt: Record<string, unknown>) => {
  const view = app = await startApp('/projects/p1/threads/t1', {
    ...workAnswers(), 'GET /api/projects/p1/executions': [row],
    'GET /api/attempts/a1/brief': { attempt: attemptOfWork({ state: 'running', ...attempt }) },
  })
  const press = async (label: string) => {
    await until(() => view.buttons(label).length > 0)
    await act(async () => view.buttons(label).at(-1)!.click())
  }
  await press('Side panel')
  await press('Executors')
  await press('T1 · Save the order · Attempt 1 · Working')
  await until(() => document.querySelector('[data-where]') !== null)
  return document.querySelector('[data-where]')!
}

it('says above an agent’s own conversation where it writes, with the way to its work', async () => {
  const line = await open({})
  expect(line.getAttribute('data-where')).toBe('isolated')
  expect(line.textContent).toContain('Separate files')
  expect(line.querySelector('a')!.getAttribute('href')).toBe('/projects/p1/works/k1')
})

it('offers no work for an agent that writes in the person’s folder', async () => {
  const line = await open({ mode: 'direct', mode_from: 'work', workspace_id: null })
  expect(line.getAttribute('data-where')).toBe('direct')
  expect(line.querySelector('a')).toBeNull()
})
