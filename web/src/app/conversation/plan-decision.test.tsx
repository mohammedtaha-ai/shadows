// @vitest-environment happy-dom
//
// The decision on a draft plan, on its card in the conversation.

import { act } from 'react'
import { afterEach, describe, expect, it } from 'vitest'
import type { Plan } from '@/api/workflows'
import { entryOfKind, planFixture, planTask, planViewEntry, userEntry } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type Answer, type TestApp, startApp, typeInto, until } from '@/test/test-app'

let open: TestApp | null = null
afterEach(() => {
  open?.unmount()
  open = null
  localStorage.clear()
})

const APPROVE = 'POST /api/workflows/w1/approve'
const QUEUE = 'POST /api/threads/t1/queue'
const SEND_BACK = 'Send back with words…'
const SUBMIT = 'Send back as my next message'

const draft = (extra: Partial<Plan> = {}) => planFixture({
  tasks: [
    planTask(1, 'Read the log', { writes: ['src/log.rs'], contract: { checks: [{ id: 'c1', run: ['cargo', 'test'] }] } }),
    planTask(2, 'Show it', { writes: ['web/log.tsx'] }),
  ],
  links: [],
  ...extra,
})

interface Core { plan: Plan }

async function start(core: Core, routes: Record<string, Answer> = {}, entries = [userEntry('u1', 'plan it'), planViewEntry('v1', 'Plan v1', 'w1')]) {
  open = await startApp('/projects/p1/threads/t1', {
    ...answers({ entries }),
    'GET /api/workflows/w1': () => Response.json(core.plan),
    [APPROVE]: async () => {
      // Core takes a moment: the button is drawn as pressed meanwhile.
      await new Promise(resolve => setTimeout(resolve, 20))
      core.plan = { ...core.plan, state: 'Frozen' }
      return Response.json({ workflow_id: 'w1', version: 1 })
    },
    ...routes,
  })
  await until(() => decision() !== null)
  return open
}

const decision = () => document.querySelector<HTMLElement>('section[aria-label="Your decision on this plan"]')
const composer = () => document.querySelector<HTMLTextAreaElement>('[data-composer-input] textarea')
const count = (app: TestApp, call: string) => app.calls.filter(made => made === call).length
const approvals = (app: TestApp) => app.bodies.filter((body): body is { expected_revision: number } =>
  typeof body === 'object' && body !== null && 'expected_revision' in body && !('ops' in body))

describe('the decision on a plan’s card', () => {
  it('says what will be done, what it writes and what no check proves', async () => {
    await start({ plan: draft() })
    const text = decision()!.textContent
    expect(text).toContain('Read the log')
    expect(text).toContain('src/log.rs')
    expect(text).toContain('1 check')
    expect(text).toContain('No check is named for T2')
  })

  it('approves the revision on the card, once, and gives the keyboard to the message box', async () => {
    const app = await start({ plan: draft({ revision: 7 }) })
    const approve = app.button('Approve')!
    await act(async () => { approve.click(); approve.click() })
    await until(() => decision() === null && app.text().includes('Approved'))
    expect(count(app, APPROVE)).toBe(1)
    expect(approvals(app)[0]?.expected_revision).toBe(7)
    await until(() => document.activeElement === composer())
  })

  it('refuses a press when a newer revision arrived under it, and shows the newer', async () => {
    const core = { plan: draft({ revision: 7 }) }
    const app = await start(core)
    const approve = () => app.button('Approve')!
    await act(async () => { approve().focus() })
    core.plan = draft({ revision: 8, title: 'Login flow, shorter', last_edit: { revision: 8, summary: 'Dropped the export', changed_tasks: [] } })
    const stream = app.sources.find(s => s.param('thread_id') === 't1')!
    await act(async () => {
      stream.caughtUp(0)
      stream.durable(1, 'WorkflowEdited', null, { workflow_id: 'w1', version: 1, revision: 8, summary: 'Dropped the export', changed_tasks: [] })
    })
    await until(() => app.text().includes('Login flow, shorter'))

    await act(async () => approve().click())
    expect(app.calls).not.toContain(APPROVE)
    expect(decision()!.textContent).toContain('The plan changed while you were looking')
    expect(decision()!.textContent).toContain('Dropped the export')

    await act(async () => approve().click())
    await until(() => count(app, APPROVE) === 1)
    expect(approvals(app)[0]?.expected_revision).toBe(8)
  })

  it('shows the newer plan when Core refuses the older one', async () => {
    const core = { plan: draft({ revision: 7 }) }
    const app = await start(core, { [APPROVE]: () => {
      core.plan = draft({ revision: 8, title: 'Login flow, shorter' })
      return Response.json({ code: 'REVISION_CONFLICT', message: 'moved' }, { status: 409 })
    } })
    await act(async () => app.button('Approve')?.click())
    await until(() => app.text().includes('Login flow, shorter') && app.text().includes('The plan changed while you were looking'))
  })

  it('offers what must be settled first in its place', async () => {
    const delivery = { approval_missing: ['part' as const], map_revision: 1, outcomes: [], parts: [], task_parts: [], tasks: [] }
    const core = { plan: draft({ delivery }) }
    const app = await start(core, {
      'GET /api/projects/p1/design/parts': { revision: 3, next: null, items: [
        { id: 'part-1', ordinal: 1, parent: null, revision: 1, content: { title: 'Reports', responsibility: '', design: '' } }] },
      'POST /api/projects/p1/design/edits': () => {
        core.plan = draft({ delivery: { ...delivery, approval_missing: [] } })
        return Response.json({ revision: 4 })
      },
    })
    const parts = () => decision()?.querySelector<HTMLSelectElement>('select[aria-label="Project Map part"]') ?? null
    await until(() => parts() !== null)
    await act(async () => {
      parts()!.value = 'part-1'
      parts()!.dispatchEvent(new Event('change', { bubbles: true }))
    })
    await act(async () => app.button('Link')?.click())
    await until(() => decision()!.textContent.includes('Nothing blocks approval.'))
    expect(app.bodies.at(-1)).toMatchObject({ expected_revision: 3,
      ops: [{ kind: 'PlanLinkPut', anchor: { kind: 'Part', id: 'part-1' }, plan: 'plan1' }] })
  })

  it('goes back with words as the next message, naming the plan, which stays a draft', async () => {
    const app = await start({ plan: draft({ revision: 7 }) }, { [QUEUE]: () => Response.json({ status: 'started', operation_id: 'op1' }, { status: 202 }) })
    await act(async () => app.button(SEND_BACK)?.click())
    const words = () => decision()?.querySelector('textarea') ?? null
    await until(() => document.activeElement === words())
    expect(app.button(SUBMIT)?.disabled).toBe(true)
    typeInto(words()!, 'Leave the export out')
    await act(async () => { app.button(SUBMIT)?.click(); app.button(SUBMIT)?.click() })
    await until(() => count(app, QUEUE) === 1 && words() === null)
    const sent = app.bodies.at(-1) as { prompt: string }
    expect(sent.prompt).toContain('Login flow')
    expect(sent.prompt).toContain('revision 7')
    expect(sent.prompt).toContain('Leave the export out')
    expect(app.button('Approve')).toBeDefined()
    expect(count(app, QUEUE)).toBe(1)
  })

  it('stands on the last card of the version only, and on none of an approved plan', async () => {
    const app = await start({ plan: draft() }, {}, [planViewEntry('v1', 'Plan v1', 'w1'), entryOfKind('a1', 'AgentMessage', 'Changed'), planViewEntry('v2', 'Plan v1', 'w1')])
    await until(() => app.container.querySelectorAll('[data-plan-card="w1"]').length === 2)
    expect(app.buttons('Approve')).toHaveLength(1)
    expect(app.container.querySelectorAll('[data-plan-card="w1"]')[1]?.contains(app.button('Approve')!)).toBe(true)
  })
})
