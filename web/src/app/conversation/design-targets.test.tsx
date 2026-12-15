// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { answers } from '@/test/fake-daemon'
import { threadFixture } from '@/test/contract-fixtures'
import { startApp, until, type TestApp, typeInto } from '@/test/test-app'

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined })

const scope = { screen: { id: 'E15', revision: 2 } }
const designer = { ...threadFixture, agent_role: 'ui_ux', design_origin: 'standalone', scope_revision: 1, targets: [scope] }
function routes(thread = designer) {
  return { ...answers(),
    'GET /api/projects/p1/threads': [thread],
    'GET /api/threads/t1': thread,
    'GET /api/threads/t1/queue': [],
    'GET /api/projects/p1/design-targets': { items: [{
      ...scope, name: 'Routers', eligible: true, tasks: [], built_revision: 1, behind: true, build_state: 'built',
      implemented_files: [{ file: 'frontend/Routers.tsx', revision: 1 }],
    }] },
  }
}

it('retains the old implementation and retries a lost clear in the same conversation', async () => {
  const calls: unknown[] = []
  const table = routes()
  const a = app = await startApp('/projects/p1/threads/t1', {
    ...table,
    'PUT /api/threads/t1/design-targets': async (r: Request) => {
      calls.push(await r.json())
      if (calls.length === 1) throw new TypeError('No reply')
      return Response.json({ ...designer, targets: [], scope_revision: 2 })
    },
  })
  await until(() => a.button('Edit targets')?.disabled === false)
  typeInto(a.container.querySelector('textarea')!, 'Keep this text')
  await act(async () => a.button('Edit targets')!.click())
  await until(() => a.text().includes('Needs update'))
  expect(a.text()).toContain('Implemented r1')
  expect(a.text()).toContain('frontend/Routers.tsx')
  await act(async () => a.button('Clear selection')!.click())
  for (const count of [1,2]) {
    await until(() => a.button('Confirm selection')?.disabled === false)
    await act(async () => a.button('Confirm selection')!.click())
    await until(() => calls.length === count)
  }
  expect(calls[0]).toMatchObject({ expected_scope_revision: 1, targets: [] })
  expect(calls[1]).toEqual(calls[0])
  expect(a.container.querySelector('textarea')?.value).toBe('Keep this text')
})

it('never unlocks linked scope when a parent is gone', async () => {
  app = await startApp('/projects/p1/threads/t1', routes({ ...designer, design_origin: 'linked' }))
  await until(() => app!.text().includes('Fixed by Planner'))
  expect(app.button('Edit targets')).toBeUndefined()
})
