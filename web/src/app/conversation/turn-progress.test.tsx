// @vitest-environment happy-dom
//
// A turn that says nothing for a while: how long it has worked and which tool is still open, from
// what the page already holds, so a quiet turn does not look like any other.

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { Person } from '@/api/person'
import type { Operation } from '@/api/threads'
import { runningOperation, userEntry } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type TestApp, startApp, until } from '@/test/test-app'

let app: TestApp | null = null
afterEach(() => {
  app?.unmount()
  app = null
})

const ago = (seconds: number) => new Date(Date.now() - seconds * 1000).toISOString()
const tail = () => document.querySelector<HTMLElement>('main [data-activity-tail]')
const call = (id: string, status: string, target: string) => JSON.stringify({
  op: 'op1', id, tool: 'Bash', kind: 'execute', title: target, target, lines: null, status, started_at: ago(5),
})

async function running(extra: Partial<Operation>, language: 'en' | 'ar' = 'en', more: Record<string, unknown> = {}) {
  const person: Person = { name: null, aylul_calls_me: null, language, theme: 'system', updated_at: null }
  const a = app = await startApp('/projects/p1/threads/t1', {
    ...answers({ entries: [userEntry('u1', 'Run the tests')], operations: [{ ...runningOperation(), ...extra }] }),
    'GET /api/me': person,
    ...more,
  }, person)
  await until(() => a.sources.some(source => source.param('thread_id') === 't1'))
  const stream = a.sources.find(source => source.param('thread_id') === 't1')!
  await act(async () => stream.caughtUp(0))
  await until(() => tail() !== null)
  return stream
}

it('counts how long the turn has worked, from when it started', async () => {
  await running({ created_at: ago(900), started_at: ago(250) })
  await until(() => /Working for 4m 1\d+s/.test(tail()!.textContent!))
  const first = tail()!.textContent
  await until(() => tail()!.textContent !== first)
  // The seconds are for the eye: nothing announces them.
  expect(tail()!.querySelector('[aria-live="polite"], [role="status"]')?.textContent).not.toContain('Working for')
})

it('names the tool that is still open, and only while it is', async () => {
  const stream = await running({ started_at: ago(30) })
  await act(async () => {
    stream.emit('tool', call('a', 'completed', 'npm run lint'))
    stream.emit('tool', call('b', 'in_progress', 'npm test'))
  })
  await until(() => tail()!.textContent!.includes('Run \u2066npm test\u2069'))
  expect(tail()!.textContent).not.toContain('npm run lint')
  await act(async () => stream.emit('tool', call('b', 'completed', 'npm test')))
  await until(() => !tail()!.textContent!.includes('npm test'))
  expect(tail()!.textContent).toContain('Working for')
})

it('says it in Arabic', async () => {
  await running({ started_at: ago(30) }, 'ar')
  await until(() => tail()!.textContent!.includes('يعمل منذ'))
})

it('an agent that asked for a permission waits: nothing on the page says that it works', async () => {
  const request = {
    thread_id: 't1', request_id: 'r1', agent: 'Planner', title: 'npm publish', asked_at: ago(5),
    options: [{ option_id: 'allow', name: 'Yes', kind: 'allow_once' }],
  }
  const stream = await running({ started_at: ago(30) }, 'en', { 'GET /api/aylul/permissions': [request] })
  await act(async () => stream.emit('tool', call('b', 'in_progress', 'npm publish')))
  await until(() => tail()!.textContent!.includes('Waiting for you'))
  expect(tail()!.textContent).not.toContain('Working for')
  expect([...document.querySelectorAll('[aria-live="polite"]')].map(status => status.textContent)).toContain('Waiting for you')
  expect(document.body.textContent).not.toMatch(/\bRunning\b/)
})

it('the step the person is asked about waits and counts nothing, while the one beside it still runs', async () => {
  const request = {
    thread_id: 't1', request_id: 'r1', agent: 'Planner', title: 'npm publish', asked_at: ago(5),
    options: [{ option_id: 'allow', name: 'Yes', kind: 'allow_once' }],
  }
  const stream = await running({ started_at: ago(30) }, 'en', { 'GET /api/aylul/permissions': [request] })
  await act(async () => {
    stream.emit('tool', call('a', 'in_progress', 'npm test'))
    stream.emit('tool', call('b', 'pending', 'npm publish'))
  })
  const row = (target: string) => [...document.querySelectorAll('[data-entry-kind="turn"] li li')].find(li => li.textContent!.includes(target))
  await until(() => row('npm publish')?.textContent?.includes('Waiting for you') === true)
  expect(row('npm publish')!.textContent).not.toMatch(/\ds/)
  expect(row('npm publish')!.querySelector('[aria-label="Running"]')).toBeNull()
  expect(row('npm test')!.textContent).toMatch(/\ds/)
  expect(row('npm test')!.querySelector('[aria-label="Running"]')).not.toBeNull()
})
