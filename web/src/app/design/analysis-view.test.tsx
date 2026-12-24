// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { answers } from '@/test/fake-daemon'
import { type TestApp, startApp, until } from '@/test/test-app'

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null })

const area = (name: string, written: number, missing: string[] = []) =>
  ({ area: name, state: written === 0 ? 'empty' : 'open', written, approved: 0, missing, conflicts: [] })

it('approves everything that waits in one press and says what was refused', async () => {
  const pending = [
    { title: 'Guards report from the field', item: { kind: 'vision', id: 'v1' } },
    { title: 'reports', item: { kind: 'element', id: 'E1', revision: 1 } },
  ]
  const a = app = await startApp('/projects/p1/workspace?view=analysis', {
    ...answers(),
    'GET /api/projects/p1/analysis': {
      stage: 'idea', open: 1, relations: [], pending, elements: [], identity: { current: null, versions: [] },
      areas: [area('vision', 1), area('tables', 1, ['no flow writes reports (E1)'])],
    },
    'POST /api/projects/p1/approvals': { results: [
      { item: pending[0]!.item, approved: true, error: null },
      { item: pending[1]!.item, approved: false, error: 'E1 r1 is not its latest revision' },
    ] },
  })
  await until(() => a.text().includes('no flow writes reports (E1)'))
  const button = Array.from(a.container.querySelectorAll('button')).find(b => b.textContent === 'Approve all 2')
  await act(async () => { button?.click() })
  await until(() => a.text().includes('E1 r1 is not its latest revision'))
  expect(a.container.querySelectorAll('[role="alert"] li')).toHaveLength(1)
})
