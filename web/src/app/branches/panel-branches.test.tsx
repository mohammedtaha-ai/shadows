// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { Branch } from '@/api/branches'
import { answers } from '@/test/fake-daemon'
import { startApp, type TestApp, until } from '@/test/test-app'

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined; localStorage.clear() })

const yes = { allowed: true, reason: null }
const no = (reason: string) => ({ allowed: false, reason })

async function openBranch(can: Partial<Branch['can']>) {
  const branch: Branch = {
    id: 'b1', task: null, state: 'review', says: 'Every task is done.', note: null, branch: 'shadows/orders', base: 'main',
    folder: null, separate_folder: false, kept_folder: null, commits: [], commit_count: 0, files: [], file_count: 0, added: 0, removed: 0,
    pull_request: null,
    can: { merge: yes, merge_anyway: no('Every check passed.'), update: yes, open_pull_request: no('Open already.'), send_comments: no('None.'), close: yes, ...can },
  }
  const read = {
    plan_id: 'p', workflow_id: 'w1', branch, task_branches: [], choices: {},
    project: { plan_branches: true, merge: 'merge', pull_requests: true, auto_merge: false },
  }
  const routes = answers()
  routes['GET /api/projects/p1/branches'] = { settings: read.project, github: { usable: false, repository: null, says: '' }, open: [{ workflow_id: 'w1' }] }
  routes['GET /api/workflows/w1/branch'] = read
  routes['POST /api/workflows/w1/branch/act'] = read
  const view = (app = await startApp('/projects/p1/threads/t1', routes))
  await until(() => view.button('Side panel') !== undefined)
  await act(async () => view.button('Side panel')!.click())
  await until(() => view.text().includes('Every task is done.'))
  return view
}

it('merges only after the person confirms', async () => {
  const view = await openBranch({})
  await act(async () => view.button('Merge')!.click())
  await until(() => document.querySelector('[role="dialog"]') !== null)
  expect(view.calls).not.toContain('POST /api/workflows/w1/branch/act')
  await act(async () => view.buttons('Merge').at(-1)!.click())
  await until(() => view.calls.includes('POST /api/workflows/w1/branch/act'))
  expect(view.bodies.at(-1)).toMatchObject({ act: 'merge', task: null })
})

it('offers no plain merge when Core refuses it, and says why', async () => {
  const view = await openBranch({ merge: no('The checks failed.'), merge_anyway: yes })
  expect(view.button('Merge')).toBeUndefined()
  expect(view.button('Merge anyway')).toBeDefined()
  expect(view.text()).toContain('The checks failed.')
})
