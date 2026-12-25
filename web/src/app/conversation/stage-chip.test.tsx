// @vitest-environment happy-dom
//
// The stage line is the Planner's lifecycle: shown in a normal project once its
// vision was begun, never in the assistant project.

import { afterEach, describe, expect, it } from 'vitest'
import { projectFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type TestApp, startApp, until } from '@/test/test-app'

let open: TestApp | null = null
afterEach(() => {
  open?.unmount()
  open = null
})

const begun = { stage: 'vision', missing: ['users'], drift: [], map_revision: 0 }

describe('the stage chip', () => {
  it('says nothing of a project where nothing was begun', async () => {
    const app = (open = await startApp('/projects/p1/new', answers()))
    await until(() => app.calls.includes('GET /api/projects/p1/stage') && app.button('Send') !== undefined)
    await new Promise((r) => setTimeout(r, 200))
    expect(app.text()).not.toContain('Stage:')
  })

  it('stage_chip_hidden_in_the_assistant_project', async () => {
    const normal = (open = await startApp('/projects/p1/new', { ...answers(), 'GET /api/projects/p1/stage': begun }))
    await until(() => normal.text().includes('Stage: vision'))
    normal.unmount()

    const table: ReturnType<typeof answers> = { ...answers(), 'GET /api/projects/p1/stage': begun }
    table['GET /api/projects'] = [{ ...projectFixture, assistant: true }]
    const aylul = (open = await startApp('/projects/p1/new', table))
    await until(() => aylul.button('Send') !== undefined || aylul.text().includes('first message'))
    await new Promise((r) => setTimeout(r, 200))
    expect(aylul.text()).not.toContain('Stage:')
  })
})
