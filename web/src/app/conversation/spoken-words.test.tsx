// @vitest-environment happy-dom
//
// What was said on a call stands in the conversation, told apart from what was typed.
import { expect, it } from 'vitest'
import { entryOfKind, userEntry } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { start } from '@/test/composer'
import { until } from '@/test/test-app'

it('shows who said the words of a call', async () => {
  const said = entryOfKind('e2', 'Spoken', 'Fix the login')
  const app = await start('/projects/p1/threads/t1', answers({ entries: [
    { ...userEntry('e1', 'Typed'), ordinal: 0 },
    { ...said, ordinal: 1, operation_id: null, author: { kind: 'User', id: 'local' } },
    { ...said, id: 'e3', ordinal: 2, operation_id: null, body: 'I am on it', author: { kind: 'Voice', id: 'live-call' } },
  ] }))
  const words = (label: string) => app.container.querySelector(`[aria-label="${label}"]`)?.parentElement?.textContent
  await until(() => words('You, aloud on a call') === 'Fix the login' && words('The voice, on a call') === 'I am on it')
  expect(app.container.querySelectorAll('[aria-label="You, aloud on a call"]')).toHaveLength(1)
})
