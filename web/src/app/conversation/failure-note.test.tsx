// @vitest-environment happy-dom
//
// A failed turn says why, and one that a usage limit stopped keeps the limit's own note.
import { expect, it } from 'vitest'
import { completedOperation } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { ready, start } from '@/test/composer'
import { until } from '@/test/test-app'

const reason = "unknown model 'MiniMax-M3[1m]' (400)"
const failed = { ...completedOperation(null), status_kind: 'Failed' as const, failure_reason: reason }

it('a failed turn shows the reason Core kept', async () => {
  const app = await start('/projects/p1/threads/t1', answers({ operations: [failed] }))
  await until(ready(app))
  await until(() => app.container.querySelector('[role="alert"]')?.textContent?.includes(reason) ?? false)
})

it('a turn stopped by a usage limit shows the limit alone', async () => {
  const limit = { account: null, reported: true, resets_at: 1 }
  const app = await start('/projects/p1/threads/t1', answers({ operations: [{ ...failed, limit }] }))
  await until(() => app.container.textContent?.includes('stopped this turn') ?? false)
  expect(app.container.textContent).not.toContain(reason)
})
