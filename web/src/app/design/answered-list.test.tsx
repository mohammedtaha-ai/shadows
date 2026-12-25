// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { answeredExamples, waitingDecision } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { startApp, type TestApp, until } from '@/test/test-app'

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined })

it('draws_Core_outcomes_and_attributes_MCP_approval', async () => {
  const [approved, ...rest] = answeredExamples
  const a = app = await startApp('/projects/p1/waiting', {
    ...answers(),
    'GET /api/external-connections': [{ id: 'c1', name: 'Claude Code' }],
    'GET /api/projects/p1/waiting': { items: [], answered: [{
      ...approved, item: { ...approved.item, approved_by: {
        agent: 'external:g1', principal: 'user:local', request: null,
      } },
    }, ...rest] },
  })
  await until(() => a.text().includes('No longer waiting · 4'))
  const history = a.container.querySelector('details')!
  expect(history.open).toBe(false)
  act(() => { history.open = true })
  await until(() => a.text().includes('Approved through Claude Code'))
  expect([...history.querySelectorAll('li')].map(row => row.textContent)).toEqual([
    expect.stringContaining('Approved through Claude Code'), expect.stringContaining('Declined'),
    expect.stringContaining('Outdated'), expect.stringContaining('Superseded'),
  ])
})

it('a_web_accept_reads_approved_by_you', async () => {
  let accepted = false
  const a = app = await startApp('/projects/p1/waiting', {
    ...answers(),
    'GET /api/projects/p1/waiting': () => Response.json(accepted ? { items: [], answered: [{
      outcome: 'approved', item: { ...waitingDecision, state: 'accepted', approved_by: {
        agent: 'human', principal: 'user:local', request: null,
      } },
    }] } : { items: [waitingDecision], answered: [] }),
    'POST /api/projects/p1/decisions/D1/accept': async (request: Request) => {
      expect(await request.json()).toMatchObject({ command_id: expect.any(String), version: 2 })
      accepted = true
      return Response.json({ ...waitingDecision, state: 'accepted' })
    },
  })
  await until(() => a.button('Accept') !== undefined)
  act(() => a.button('Accept')?.click())
  await until(() => a.text().includes('No proposal is waiting for you.') && a.text().includes('No longer waiting · 1'))
  act(() => { a.container.querySelector('details')!.open = true })
  await until(() => a.text().includes('Approved by you'))
})

it('names_the_planner_and_its_withdrawn_and_outdated_cards', async () => {
  const planner = {
    ...answeredExamples[0].item, id: 'planner-card', thread_id: 't1', grant_id: null,
    connection_id: null, status: 'Superseded' as const,
  }
  const a = app = await startApp('/projects/p1/waiting', {
    ...answers(),
    'GET /api/projects/p1/waiting': { items: [], answered: [
      { outcome: 'withdrawn', item: { ...planner, withdrawn_at: '2026-12-21T00:00:00Z' } },
      { outcome: 'outdated', item: { ...planner, id: 'planner-old', status: 'Pending' as const, outdated: true } },
    ] },
  })
  await until(() => a.text().includes('No longer waiting · 2'))
  const history = a.container.querySelector('details')!
  act(() => { history.open = true })
  const rows = () => [...history.querySelectorAll('li')].map(row => row.textContent ?? '')
  await until(() => rows().every(row => row.includes('From the Planner')))
  expect(rows()[0]).toContain('Withdrawn by the Planner')
  expect(rows()[1]).toContain('Outdated — ask the Planner to propose again')
})
