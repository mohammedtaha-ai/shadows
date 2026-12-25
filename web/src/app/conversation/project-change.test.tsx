// @vitest-environment happy-dom
//
// The project files an agent changed itself: which, why, and how much could go wrong.

import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, it } from 'vitest'
import type { ThreadEntry } from '@/api/threads'
import { entryOfKind } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { startApp, until } from '@/test/test-app'
import { ProjectChangeLine } from './project-change'

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
afterEach(() => { document.body.innerHTML = '' })

const change = (card: NonNullable<ThreadEntry['card']>): ThreadEntry => ({ ...entryOfKind('c1', 'ProjectChange', 'x'), card })
const noted = (card: NonNullable<ThreadEntry['card']>) =>
  change({ paths: ['src/a.ts'], reason: 'Renamed the helper', noted: true, written: true, ...card })

async function draw(entry: ThreadEntry, readOnly = false): Promise<HTMLElement> {
  const host = document.createElement('div')
  document.body.append(host)
  await act(async () => createRoot(host).render(<ProjectChangeLine entry={entry} readOnly={readOnly} />))
  return host
}

// These two have no weight: cards of a Core that did not weigh a change.
it('a_project_change_shows_its_reason', async () => {
  const host = await draw(change({ paths: ['src/a.ts', 'src/b.ts'], reason: 'Renamed the helper', noted: true }))
  expect(host.textContent).toContain('src/a.ts')
  expect(host.textContent).toContain('src/b.ts')
  expect(host.textContent).toContain('Renamed the helper')
  expect(host.textContent).not.toContain('Nothing dangerous')
  const unnoted = await draw(change({ paths: ['src/a.ts', 'src/b.ts'], reason: null, noted: false }))
  expect(unnoted.textContent).toContain('no reason given')
})

it('a_change_by_nobody_known_is_not_the_agents', async () => {
  const host = await draw(change({ paths: ['src/a.ts'], more: 4, reason: null, noted: false, by: 'unknown', asked: false }))
  expect(host.textContent).toContain('Not known who changed them')
  expect(host.textContent).not.toContain('no reason given')
  expect(host.textContent).toContain('and 4 more')
})

it('a_light_change_asks_nothing_and_says_that_it_is_in_the_folder', async () => {
  const host = await draw(noted({ tier: 'ordinary', reasons: [], gone: ['src/a.ts'], by_name: 0 }))
  expect(host.textContent).toContain('Nothing dangerous was found')
  expect(host.textContent).toContain('src/a.ts · deleted')
  expect(host.textContent).toContain('already in your project folder')
  expect(host.querySelector('button')).toBeNull()
})

it('a_change_the_agent_only_spoke_of_is_not_said_to_be_in_the_folder', async () => {
  const host = await draw(noted({ written: false, tier: 'ordinary', reasons: [], by_name: 1 }))
  expect(host.textContent).toContain('said it would change')
  expect(host.textContent).not.toContain('already in your project folder')
})

it('a_dangerous_change_names_the_file_and_why', async () => {
  const host = await draw(noted({
    paths: ['src/a.ts', 'src/login.ts'], tier: 'guarded', reasons: [{ rule: 'access', path: 'src/login.ts' }], by_name: 0,
  }))
  expect(host.textContent).toContain('could do harm')
  expect(host.textContent).toContain('src/login.ts: decides who gets in')
  // Shadows' own question stands beside it, with the answers.
  expect(host.querySelector('button')).toBeNull()
})

it('says_when_names_were_all_there_was_to_weigh', async () => {
  const all = await draw(noted({ paths: ['a.ts', 'b.ts'], tier: 'ordinary', reasons: [], by_name: 2 }))
  expect(all.textContent).toContain('Only the file names were weighed')
  const some = await draw(noted({ paths: ['a.ts', 'b.ts'], tier: 'ordinary', reasons: [], by_name: 1 }))
  expect(some.textContent).not.toContain('Only the file names')
  expect(some.textContent).toContain('by their name only: 1')
})

it('a_change_others_depend_on_offers_a_plan_and_sends_nothing', async () => {
  const entry = noted({ paths: ['api/openapi.json'], tier: 'shared', reasons: [{ rule: 'api_contract', path: 'api/openapi.json' }], by_name: 0 })
  expect((await draw(entry, true)).querySelector('button')).toBeNull()
  document.body.innerHTML = ''
  const app = await startApp('/projects/p1/threads/t1', answers({ entries: [entry] }))
  try {
    await until(() => app.button('Make a plan for it') !== undefined)
    const box = () => document.querySelector<HTMLTextAreaElement>('[data-composer-input] textarea')!
    await act(async () => app.button('Make a plan for it')?.click())
    await until(() => box().value.includes('api/openapi.json'))
    expect(app.calls.filter(call => call === 'POST /api/threads/t1/turns' || call === 'POST /api/threads/t1/queue')).toEqual([])
  } finally { app.unmount() }
})
