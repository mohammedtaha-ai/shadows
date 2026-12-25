// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { waitingDecision, waitingMap, waitingVision } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { startApp, type TestApp, until } from '@/test/test-app'

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined })

it('shows_one_item_at_a_time_and_skip_wraps', async () => {
  const a = app = await startApp('/projects/p1/waiting', {
    ...answers(),
    'GET /api/projects/p1/waiting': { items: [waitingVision, waitingDecision, waitingMap], answered: [] },
    'GET /api/external-connections': [{ id: 'c1', name: 'Claude Code' }],
  })
  await until(() => a.text().includes('1 of 3') && a.text().includes('From Claude Code'))
  expect(a.text()).toContain('Next: 1 decision, 1 map change')
  expect(a.text()).not.toContain('Choose SQLx')
  act(() => a.button('Skip')?.click())
  await until(() => a.text().includes('2 of 3') && a.text().includes('Choose SQLx'))
  act(() => a.button('Skip')?.click())
  await until(() => a.text().includes('3 of 3'))
  act(() => a.button('Skip')?.click())
  await until(() => a.text().includes('1 of 3'))
})

it('opens_the_proposal_the_address_names_and_goes_on_from_it', async () => {
  const a = app = await startApp(`/projects/p1/waiting#${waitingMap.id}`, {
    ...answers(),
    'GET /api/projects/p1/waiting': { items: [waitingVision, waitingDecision, waitingMap], answered: [] },
  })
  await until(() => a.text().includes('3 of 3'))
  act(() => a.button('Skip')?.click())
  await until(() => a.text().includes('1 of 3'))
})

it('declines_the_selected_decision_revision_then_shows_the_next_item', async () => {
  let declined = false
  const a = app = await startApp('/projects/p1/waiting', {
    ...answers(),
    'GET /api/projects/p1/waiting': () => Response.json({
      items: declined ? [waitingVision] : [waitingDecision, waitingVision], answered: [],
    }),
    'POST /api/projects/p1/decisions/D1/decline': async (request: Request) => {
      expect(await request.json()).toMatchObject({ command_id: expect.any(String), version: 2 })
      declined = true
      return Response.json({ kind: 'decision', id: 'D1', version: 2 })
    },
  })
  await until(() => a.text().includes('Choose SQLx'))
  act(() => a.button('Decline')?.click())
  await until(() => a.text().includes('Ship the terminal tool') && a.text().includes('1 of 1'))
})

it('a_list_that_could_not_be_read_says_so_and_reads_again_when_asked', async () => {
  let lost = true
  const a = app = await startApp('/projects/p1/waiting', {
    ...answers(),
    'GET /api/projects/p1/waiting': () => lost
      ? Response.json({ error: { code: 'INTERNAL', message: 'broken' } }, { status: 500 })
      : Response.json({ items: [waitingDecision], answered: [] }),
  })
  await until(() => document.querySelector('main [role="alert"]') !== null)
  expect(a.text()).not.toContain('No proposal is waiting for you.')
  lost = false
  act(() => a.button('Retry')?.click())
  await until(() => a.text().includes('Choose SQLx'))
  expect(document.querySelector('main [role="alert"]')).toBeNull()
})

it('empty_says_nothing_waits', async () => {
  const a = app = await startApp('/projects/p1/waiting', answers())
  await until(() => a.text().includes('No proposal is waiting for you.'))
})

it('a_stale_accept_rereads_waiting_and_keeps_the_refusal_visible', async () => {
  let answeredElsewhere = false
  const a = app = await startApp('/projects/p1/waiting', {
    ...answers(),
    'GET /api/projects/p1/waiting': () => Response.json({
      items: answeredElsewhere ? [waitingVision] : [waitingDecision, waitingVision], answered: [],
    }),
    'POST /api/projects/p1/decisions/D1/accept': () => {
      answeredElsewhere = true
      return Response.json({ code: 'DECISION_STALE', message: 'A new version arrived' }, { status: 409 })
    },
  })
  await until(() => a.text().includes('Choose SQLx'))
  act(() => a.button('Accept')?.click())
  await until(() => a.text().includes('This decision changed.') && a.text().includes('1 of 1'))
  expect(a.text()).toContain('Ship the terminal tool')
})

it('reuses_the_command_on_retry_of_the_same_accept', async () => {
  let attempts = 0
  const a = app = await startApp('/projects/p1/waiting', {
    ...answers(),
    'GET /api/projects/p1/waiting': () => Response.json({
      items: attempts > 1 ? [] : [waitingVision], answered: [],
    }),
    'POST /api/projects/p1/vision-proposals/external-proposal/approve': () =>
      ++attempts === 1
        ? Response.json({ code: 'INVALID_COMMAND', message: 'please retry' }, { status: 422 })
        : Response.json({ revision: 1 }),
  })
  await until(() => a.button('Accept') !== undefined)
  act(() => a.button('Accept')?.click())
  await until(() => a.text().includes('please retry') && a.button('Accept')?.disabled === false)
  act(() => a.button('Accept')?.click())
  await until(() => a.text().includes('No proposal is waiting for you.'))
  expect(a.bodies[0]).toEqual(a.bodies[1])
})

const plannerVision = {
  ...waitingVision, id: 'planner-card', thread_id: 't1', grant_id: null, connection_id: null,
  entry_ordinal: 7, text: 'Sell books',
}

it('lists_a_planner_card_with_its_conversation_link_and_accepts_it', async () => {
  let approved = false
  const a = app = await startApp('/projects/p1/waiting', {
    ...answers(),
    'GET /api/external-connections': [{ id: 'c1', name: 'Claude Code' }],
    'GET /api/projects/p1/waiting': () => Response.json({
      items: approved ? [waitingVision] : [plannerVision, waitingVision], answered: [],
    }),
    'POST /api/projects/p1/vision-proposals/planner-card/approve': async (request: Request) => {
      expect(await request.json()).toMatchObject({ command_id: expect.any(String) })
      approved = true
      return Response.json({})
    },
  })
  await until(() => a.text().includes('From the Planner · '))
  const source = [...a.container.querySelectorAll('p')].find(p => p.textContent?.startsWith('From the Planner'))
  expect(source?.querySelector('a')?.getAttribute('href')).toBe('/projects/p1/threads/t1#entry-7')
  expect(source?.textContent).toBe('From the Planner · Conversation 1')
  act(() => a.button('Accept')?.click())
  await until(() => approved && a.text().includes('From Claude Code') && a.text().includes('1 of 1'))
})
