// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, beforeEach, expect, it } from 'vitest'
import { startApp, type TestApp, typeInto, until } from '@/test/test-app'
import { attemptOfWork, runOfWork, unjudgedAnswers, workChangesFixture, workFixture } from '@/test/work-fixtures'

let app: TestApp | undefined
beforeEach(() => { window.localStorage.clear() })
afterEach(() => { app?.unmount(); app = undefined })

const TASK = 'GET /api/workflows/w1/versions/1/tasks/1'
const ATTEMPTS = `${TASK}/attempts`
const SEND = 'POST /api/works/k1/send-back'
const by = (kind: 'agent' | 'person') => kind === 'agent' ? { kind, name: 'Codex' } : { kind }
const commit = (id: string, writer: 'agent' | 'person') => ({ commit: id.repeat(12), subject: 'Saved', at: '2026-12-24T11:30:00Z', writer: by(writer) })
const second = (over: Record<string, unknown> = {}) => attemptOfWork({
  id: 'a2', number: 2, state: 'failed', commit: null, addition: 'Round the total up', not_verified: null, range: null, ...over,
})

/** The first try reported a result, the person sent it back, and the second try is as `over` says. */
const triedAgain = (changes = workChangesFixture({ commits: [commit('b', 'agent')] as never }), over: Record<string, unknown> = {}) => ({
  ...unjudgedAnswers({ changes }),
  [TASK]: runOfWork({}, second(over)),
  [ATTEMPTS]: [second(over), attemptOfWork()],
})

const text = () => app!.text()
async function open(answers: Record<string, unknown>) {
  app = await startApp('/projects/p1/works/k1', answers as never)
  await until(() => app!.button('Take over') !== undefined && app!.button('Reject') !== undefined)
}

it('keeps the result from before when a later try ended with nothing, with what proved it and every way on', async () => {
  await open(triedAgain())
  await until(() => text().includes('The checks prove everything that was agreed.'))
  expect(text()).toContain('stopped without changing anything')
  expect(text()).toContain('stands as it was')
  expect(text()).not.toContain('stopped before it had a result')
  expect(app!.button('Done, and take it into my folder')).toBeDefined()
  expect(app!.button('Take over')).toBeDefined()
})

it('does not say that nothing changed when the later try left something', async () => {
  await open(triedAgain(workChangesFixture({ commits: [commit('b', 'agent'), commit('d', 'agent')] as never })))
  await until(() => text().includes('stands as it was'))
  expect(text()).not.toContain('without changing anything')
  expect(text()).toContain('does not come in with it')
})

it('says that a first try stopped before it had a result, for there is none to fall back on', async () => {
  await open({ ...unjudgedAnswers(), [TASK]: runOfWork({}, { state: 'failed', commit: null }), [ATTEMPTS]: [attemptOfWork({ state: 'failed', commit: null })] })
  await until(() => text().includes('Its agent stopped before it had a result.'))
  expect(text()).not.toContain('stands as it was')
})

it('sends it again with the words that were lost on the try that failed', async () => {
  await open({ ...triedAgain(), [SEND]: workFixture({ state: 'open', result: null, result_tree: null }) })
  await until(() => app!.button('Send it again') !== undefined)
  act(() => app!.button('Send it again')!.click())
  await until(() => document.querySelector('textarea') !== null)
  expect(document.querySelector('textarea')!.value).toBe('Round the total up')
})

it('says that the words were sent only until the try they began has ended', async () => {
  let run = runOfWork()
  let attempts = [attemptOfWork()]
  await open({
    ...unjudgedAnswers({ changes: workChangesFixture({ commits: [commit('b', 'agent')] as never }) }),
    [TASK]: () => Response.json(run), [ATTEMPTS]: () => Response.json(attempts),
    [SEND]: () => {
      run = runOfWork({}, second({ state: 'running' }))
      attempts = [second({ state: 'running' }), attemptOfWork()]
      return Response.json(workFixture({ state: 'open', result: null, result_tree: null }))
    },
  })
  await until(() => app!.button('Send back') !== undefined)
  act(() => app!.button('Send back')!.click())
  await until(() => document.querySelector('textarea') !== null)
  typeInto(document.querySelector('textarea')!, 'Round the total up')
  act(() => [...document.querySelectorAll('button')].filter(button => button.textContent === 'Send back').at(-1)!.click())
  await until(() => text().includes('The agent gets your words'))
  run = runOfWork({}, second())
  attempts = [second(), attemptOfWork()]
  await act(async () => { await app!.queryClient.invalidateQueries() })
  await until(() => text().includes('stands as it was'))
  expect(text()).not.toContain('The agent gets your words')
})
