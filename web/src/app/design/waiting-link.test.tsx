// @vitest-environment happy-dom
import { afterEach, expect, it } from 'vitest'
import { waitingMap, waitingVision } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { galaxyFixture } from '@/test/galaxy-fixture'
import { startApp, type TestApp, until } from '@/test/test-app'

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined })

it('counts_the_kinds_waiting_items_and_links_to_the_queue', async () => {
  const a = app = await startApp('/projects/p1/galaxy?view=list', {
    ...answers(), 'GET /api/projects/p1/galaxy': galaxyFixture(),
    'GET /api/projects/p1/waiting': { items: [waitingVision, waitingMap, { ...waitingMap, id: 'm2' }], answered: [] },
    'GET /api/projects/p1/map-proposals': [waitingMap],
  })
  await until(() => a.text().includes('2 waiting for you'))
  const links = [...a.container.querySelectorAll('a')]
  expect(links.find(link => link.textContent?.includes('2 waiting for you'))?.getAttribute('href'))
    .toBe('/projects/p1/waiting')
  expect(a.button('Approve map')).toBeUndefined()
})

it('shows_nothing_when_the_kind_has_none', async () => {
  const a = app = await startApp('/projects/p1/workspace', answers())
  await until(() => a.container.querySelector('h1')?.textContent === 'Vision')
  expect(a.text()).not.toContain('0 waiting for you')
})

it('the_pending_aside_links_only_proposals_with_a_conversation', async () => {
  const a = app = await startApp('/projects/p1/workspace', {
    ...answers(),
    'GET /api/projects/p1/vision-proposals': [
      waitingVision, { ...waitingVision, id: 'planner', thread_id: 't1', grant_id: null },
    ],
    'GET /api/projects/p1/waiting': { items: [waitingVision], answered: [] },
  })
  await until(() => a.text().includes('1 proposal awaits your approval') && a.text().includes('1 waiting for you'))
  expect(a.container.querySelectorAll('aside[role="status"] a')).toHaveLength(1)
  expect(a.button('Approve')).toBeUndefined()
})
