// @vitest-environment happy-dom

import type { FitViewOptions } from '@xyflow/react'
import { act } from 'react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { ElementPin, ElementView } from '@/api/project-state'
import type { Person } from '@/api/person'
import { planUsageQuery } from '@/api/runs'
import { planProgressQuery, type Plan, type PlanVersions } from '@/api/workflows'
import { answers } from '@/test/fake-daemon'
import { planFixture, planListing, planTask, taskProgress } from '@/test/contract-fixtures'
import { FakeResizeObserver, resize } from '@/test/fake-resize-observer'
import { type TestApp, startApp, until } from '@/test/test-app'

// Every fit the graph asks React Flow for, which does the rest unchanged.
const fits = vi.hoisted(() => [] as (FitViewOptions | undefined)[])
vi.mock('@xyflow/react', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@xyflow/react')>()
  const { useMemo } = await import('react')
  return {
    ...actual,
    useReactFlow: () => {
      const api = actual.useReactFlow()
      return useMemo(
        () => ({
          ...api,
          fitView: (options?: FitViewOptions) => {
            fits.push(options)
            return api.fitView(options)
          },
        }),
        [api],
      )
    },
  }
})

const PAGE = '/projects/p1/workflows/w1'

let app: TestApp | null = null
afterEach(() => {
  app?.unmount()
  app = null
  vi.unstubAllGlobals()
})

/** The graph node of task `T{n}`. */
function node(n: number): HTMLElement | null {
  return document.querySelector<HTMLElement>(`.react-flow__node[data-id="t${n}"]`)
}

/** Answers `plans` in turn, then the last one for every later read. */
function inTurn(...plans: Plan[]) {
  let reads = 0
  return () => Response.json(plans[Math.min(reads++, plans.length - 1)])
}

function getsOfPlan(a: TestApp): number {
  return a.calls.filter((c) => c === 'GET /api/workflows/w1').length
}

describe('the plan page', () => {
  it('shows Core’s plan usage total with partial and unknown attempts', async () => {
    let partial = true
    const routes = answers({ plan: planFixture({ state: 'Frozen' }) })
    routes['GET /api/workflows/w1/versions/1/usage'] = () => Response.json({
      tasks: [], total: { tokens: { input: 800, output: 107_500, cache_read: 200_000, cache_write: 0 }, tool_calls: 8 },
      partial, unknown: 1,
    })
    const a = (app = await startApp(PAGE, routes))
    const usage = () => a.container.querySelector('[aria-label="Plan usage"]')?.textContent ?? ''
    await until(() => usage().includes('107.5k out'))
    expect(usage()).toContain('200k cache read')
    expect(usage()).toContain('so far')
    expect(usage()).toContain('1 unknown')
    partial = false
    const project = a.sources.find(source => new URL(source.url).pathname === '/api/projects/p1/events')!
    await act(async () => {
      project.caughtUp(0)
      project.durable(1, 'TaskProgressChanged', null, { project_id: 'p1', workflow_id: 'w1', version: 1, task: 1, attempt_id: 'a1' })
    })
    await until(() => usage().includes('107.5k out') && !usage().includes('so far'))
  })

  it('keeps the usage numbers behind one press, but says at once when they could not be read', async () => {
    const routes = answers({ plan: planFixture({ state: 'Frozen' }) })
    let refused = false
    routes['GET /api/workflows/w1/versions/1/usage'] = () => refused
      ? Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'usage is unavailable' }, { status: 500 })
      : Response.json({ tasks: [], total: { tokens: null, tool_calls: 8 }, partial: false, unknown: 0 })
    const a = (app = await startApp(PAGE, routes))
    const closed = () => [...a.container.querySelectorAll('details:not([open]) > :not(summary)')]
    await until(() => a.container.querySelector('[aria-label="Plan usage"]') !== null)
    expect(closed().some(part => part.matches('[aria-label="Plan usage"]'))).toBe(true)
    expect([...a.container.querySelectorAll('summary')].some(summary => summary.textContent === 'Usage')).toBe(true)

    refused = true
    await act(async () => { await a.queryClient.refetchQueries({ queryKey: planUsageQuery('w1', 1).queryKey }) })
    await until(() => a.text().includes('usage is unavailable'))
    expect(closed().some(part => part.textContent?.includes('usage is unavailable'))).toBe(false)
    refused = false
    await act(async () => a.button('Retry')?.click())
    await until(() => !a.text().includes('usage is unavailable'))
  })

  it('says that the plan could not be read, and reads it again when asked', async () => {
    let refused = true
    const plan = planFixture()
    const a = (app = await startApp(PAGE, { ...answers({ plan }), 'GET /api/workflows/w1': () => refused
      ? Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'storage is unavailable' }, { status: 500 }) : Response.json(plan) }))
    await until(() => a.text().includes('The plan could not be read.'))
    refused = false
    await act(async () => a.button('Retry')?.click())
    await until(() => a.button('T1') !== undefined)
  })

  it('shows an archive failure so the person can retry it', async () => {
    const routes = answers({ plan: planFixture() })
    routes['POST /api/plans/plan1/archive'] = () => Response.json(
      { code: 'STORAGE_UNAVAILABLE', message: 'storage is unavailable' }, { status: 500 },
    )
    const a = (app = await startApp(PAGE, routes))
    await until(() => a.button('Archive') !== undefined)
    await act(async () => a.button('Archive')?.click())
    await until(() => a.text().includes('storage is unavailable'))
    expect(a.button('Archive')?.disabled).toBe(false)
  })

  it('refetches the plan when the project stream names it', async () => {
    let current = planFixture()
    const a = (app = await startApp(PAGE, answers({
      plan: () => Response.json(current), plans: [planListing(current)],
    })))
    await until(() => node(2) !== null)
    const sources = a.sources.filter((s) => new URL(s.url).pathname === '/api/projects/p1/events')
    expect(sources).toHaveLength(1)
    const source = sources[0]
    if (source === undefined) throw new Error('the project stream was not opened')
    const reads = getsOfPlan(a)
    const versions = a.calls.filter((c) => c === 'GET /api/plans/plan1').length
    const lists = a.calls.filter((c) => c === 'GET /api/projects/p1/workflows').length
    current = planFixture({ revision: 1, tasks: [...current.tasks, planTask(3, 'Live project edit')] })
    await act(async () => {
      source.caughtUp(0)
      source.durable(1, 'WorkflowEdited', null, { plan_id: 'plan1', workflow_id: 'w1' })
    })
    await until(() => node(3)?.textContent?.includes('Live project edit') === true)
    expect(getsOfPlan(a)).toBeGreaterThan(reads)
    expect(a.calls.filter((c) => c === 'GET /api/plans/plan1').length).toBeGreaterThan(versions)
    expect(a.calls.filter((c) => c === 'GET /api/projects/p1/workflows').length).toBeGreaterThan(lists)
    // Archive is plan-wide even when the notification names a newer version.
    current = { ...current, plan_state: 'Archived' }
    await act(async () => {
      source.durable(2, 'PlanArchived', null, { plan_id: 'plan1', workflow_id: 'w2' })
    })
    await until(() => a.text().includes('Archived · read only'))
  })

  it('shows Draft v2 with its blockers above Approve', async () => {
    const plan = planFixture({
      version: 2,
      blockers: [{ message: 'T2 has no acceptance items' }],
    })
    const a = (app = await startApp(PAGE, answers({ plan, plans: [planListing(plan)] })))
    await until(() => a.button('Approve') !== undefined)

    expect(a.container.textContent).toContain('Draft v2')
    const blocker = [...a.container.querySelectorAll('li')].find(
      (li) => li.textContent === 'T2 has no acceptance items',
    )
    if (blocker === undefined) throw new Error('the blocker is not listed')
    const approve = a.button('Approve')
    if (approve === undefined) throw new Error('no Approve')
    // Above it, and Approve stays enabled: pressed anyway, it shows the 422.
    expect(blocker.compareDocumentPosition(approve) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(approve.disabled).toBe(false)
  })

  it('approve sends the revision it showed', async () => {
    const a = (app = await startApp(
      PAGE,
      answers({ plan: inTurn(planFixture({ revision: 7 }), planFixture({ state: 'Frozen', revision: 7 })) }),
    ))
    await until(() => a.button('Approve') !== undefined)
    const reads = getsOfPlan(a)

    await act(async () => a.button('Approve')?.click())
    await until(() => a.calls.includes('POST /api/workflows/w1/approve'))

    const body = a.bodies.at(-1) as { command_id: string; expected_revision: number }
    expect(body.expected_revision).toBe(7)
    expect(body.command_id).toMatch(/^[0-9a-f-]{36}$/)
    // The answer is an `Approved`, not the plan: the page reads the plan again.
    await until(() => getsOfPlan(a) > reads)
    await until(() => a.container.textContent?.includes('Approved v1') === true)
    expect(a.button('Approve')).toBeUndefined()
  })

  it('a revision conflict on Approve refetches and says the plan changed', async () => {
    const seen = planFixture({ revision: 3 })
    const changed = planFixture({
      revision: 4,
      tasks: [...seen.tasks, planTask(3, 'Session timeout')],
    })
    const a = (app = await startApp(
      PAGE,
      answers({
        plan: inTurn(seen, changed),
        approve: () =>
          Response.json(
            { code: 'REVISION_CONFLICT', message: 'the plan changed', current_revision: 4 },
            { status: 409 },
          ),
      }),
    ))
    await until(() => a.button('Approve') !== undefined)

    await act(async () => a.button('Approve')?.click())
    await until(() =>
      a.text().includes('The plan changed while you were looking; review it again'),
    )
    // What changed is on screen before the person can approve it.
    await until(() => node(3)?.textContent?.includes('Session timeout') === true)

    await act(async () => a.button('Approve')?.click())
    await until(() => a.calls.filter((c) => c === 'POST /api/workflows/w1/approve').length === 2)
    const [first, second] = a.bodies.slice(-2) as { command_id: string; expected_revision: number }[]
    expect(first?.expected_revision).toBe(3)
    expect(second?.expected_revision).toBe(4)
    // A different request is a new command.
    expect(second?.command_id).not.toBe(first?.command_id)
  })

  it('shows the problems when approval is refused as invalid', async () => {
    const a = (app = await startApp(
      PAGE,
      answers({
        approve: () =>
          Response.json(
            {
              code: 'WORKFLOW_VALIDATION_FAILED',
              message: 'T1 has no goal; T2 has no acceptance items',
              problems: ['T1 has no goal', 'T2 has no acceptance items'],
            },
            { status: 422 },
          ),
      }),
    ))
    await until(() => a.button('Approve') !== undefined)
    await act(async () => a.button('Approve')?.click())
    await until(() => a.text().includes('T2 has no acceptance items'))
    const items = [...a.container.querySelectorAll('[role="alert"] li')].map((li) => li.textContent)
    expect(items).toEqual(['T1 has no goal', 'T2 has no acceptance items'])
  })

  it('an approved plan has no Approve and shows the banner', async () => {
    const a = (app = await startApp(
      PAGE,
      answers({ plan: planFixture({ state: 'Frozen', frozen_at: '2026-09-25T01:00:00Z' }) }),
    ))
    await until(() => a.text().includes('Approved v1 · editing creates draft v2'))
    expect(a.button('Approve')).toBeUndefined()
  })

  it('an approved plan whose next version exists says so, not that editing creates it', async () => {
    const plan = planFixture({ state: 'Frozen', frozen_at: '2026-09-25T01:00:00Z', next: 'w2' })
    const a = (app = await startApp(PAGE, answers({ plan })))
    await until(() => a.text().includes('Approved v1 · v2 is its next version'))
    expect(a.text()).not.toContain('editing creates')
  })

  it('changed tasks are marked', async () => {
    const plan = planFixture({
      previous: 'w0',
      last_edit: { revision: 3, summary: 'Renamed T2', changed_tasks: [2] },
    })
    app = await startApp(PAGE, answers({ plan }))
    await until(() => node(2) !== null)

    expect(node(2)?.textContent).toContain('changed')
    expect(node(1)?.textContent).not.toContain('changed')
  })

  it('a first version marks nothing as changed, since all of it is new', async () => {
    const plan = planFixture({ last_edit: { revision: 3, summary: 'Wrote the tasks', changed_tasks: [1, 2] } })
    app = await startApp(PAGE, answers({ plan }))
    await until(() => node(2) !== null)
    for (const n of [1, 2]) expect(node(n)?.textContent).not.toContain('changed')
  })

  it('a completes_after edge is dashed and labelled', async () => {
    const plan = planFixture({
      tasks: [planTask(1, 'Schema'), planTask(2, 'Login screen'), planTask(3, 'Audit')],
      links: [
        { task: 2, after: 1, kind: 'needs', label: 'the users table', waiting_items: [] },
        { task: 3, after: 2, kind: 'completes_after', label: 'the final screen', waiting_items: [1] },
      ],
    })
    const a = (app = await startApp(PAGE, answers({ plan })))
    await until(() => document.querySelector('[data-link="completes_after-2-3"]') !== null)

    const dashed = document.querySelector<SVGPathElement>('path[data-link="completes_after-2-3"]')
    const solid = document.querySelector<SVGPathElement>('path[data-link="needs-1-3"], path[data-link="needs-1-2"]')
    expect(dashed?.style.strokeDasharray).not.toBe('')
    expect(solid?.style.strokeDasharray ?? '').toBe('')
    const label = document.querySelector('div[data-link="completes_after-2-3"]')
    expect(label?.textContent).toBe('the final screen')
    expect(node(3)?.textContent).toContain('1 part waits for T2')
    expect(a.text()).toContain('the users table')
  })

  it('draws the progress Core gives: the count, a third bar, a running mark and a link per task', async () => {
    const plan = planFixture({ tasks: [planTask(1, 'Schema'), planTask(2, 'API'), planTask(3, 'Screen')] })
    const a = (app = await startApp(PAGE, answers({ plan, progress: [
      taskProgress(1, { done: true, done_at: '2026-11-18T00:00:00Z', state: 'committed' }),
      taskProgress(2, { state: 'running' }),
      taskProgress(3),
    ] })))
    await until(() => a.text().includes('3 tasks · 1 done'))

    const block = document.querySelector('section[aria-label="Plan progress"]')
    expect(block?.textContent).not.toContain('Planned')
    expect(document.querySelector('section[aria-label="Plan progress (planned)"]')).toBeNull()
    const bar = block?.querySelector<HTMLElement>('[role="progressbar"]')
    expect(bar?.getAttribute('aria-valuenow')).toBe('1')
    expect(bar?.firstElementChild?.getAttribute('style')).toContain('33.3')
    const marks = [...block?.querySelectorAll('a') ?? []]
    expect(marks.map((m) => m.textContent)).toEqual(['T1', 'T2', 'T3'])
    expect(marks.map((m) => m.getAttribute('data-mark'))).toEqual(['done', 'working', 'not_started'])
    expect(marks[1]?.getAttribute('href')).toContain('task=2')
  })

  it('shows "— done" and the error while the progress read fails', async () => {
    const a = (app = await startApp(PAGE, answers({ plan: planFixture(), progress: () => Response.json(
      { code: 'STORAGE_UNAVAILABLE', message: 'progress is unavailable' }, { status: 500 },
    ) })))
    await until(() => a.text().includes('progress is unavailable'))
    expect(a.text()).toContain('2 tasks · — done')
  })

  // What each task's mark in the plan header says of it, to a screen reader and on hover.
  const marks = () => [...document.querySelectorAll('section[aria-label="Plan progress"] a, section[aria-label="تقدّم الخطة"] a')]
    .map(mark => mark.getAttribute('aria-label') ?? mark.getAttribute('title') ?? '')
  const begun = planFixture({ state: 'Frozen', tasks: [1, 2, 3, 4, 5].map(n => planTask(n, `Step ${n}`)) })
  const begunProgress = [taskProgress(1, { state: 'committed' }), taskProgress(2, { state: 'failed' }),
    taskProgress(3, { state: 'stopped' }), taskProgress(4, { state: 'interrupted' }), taskProgress(5)]

  it('says where each begun task stands, and "not started" only of one nothing began', async () => {
    app = await startApp(PAGE, answers({ plan: begun, progress: begunProgress }))
    await until(() => marks().some(text => text.includes('ot started')))
    expect(marks().map(text => text.split(' · ').at(-1))).toEqual(
      ['Waits for review', 'Failed', 'Stopped', 'Cut by a restart', 'Not started'])
    // A commit nobody judged is not a success, so it never wears the colour of one.
    const committed = document.querySelector('section[aria-label="Plan progress"] a')!
    expect(committed.outerHTML).not.toContain('success')
  })

  it('says on each card of the diagram how its task stands, and nothing on a draft, where nothing can begin', async () => {
    const card = (n: number) => node(n)?.querySelector('[data-task-state]')?.textContent
    app = await startApp(PAGE, answers({ plan: begun, progress: begunProgress }))
    await until(() => card(2) === 'Failed')
    expect([1, 2, 3, 4, 5].map(card)).toEqual(['Waits for review', 'Failed', 'Stopped', 'Cut by a restart', 'Not started'])
    app.unmount()

    app = await startApp(PAGE, answers({ plan: { ...begun, state: 'Draft' }, progress: begunProgress }))
    await until(() => node(2) !== null && marks().length === 5)
    expect([1, 2, 3, 4, 5].map(card)).toEqual([undefined, undefined, undefined, undefined, undefined])
  })

  it.each([
    ['none began', {}, 'Not started'],
    ['one runs', { state: 'running' }, 'Working'],
    ['one is done and one waits', { state: 'committed', done: true }, 'Begun, not finished'],
    ['one failed', { state: 'failed' }, 'Begun, not finished'],
  ] as const)('tells a divided task, which no try of its own runs, by its parts: %s', async (_name, first, words) => {
    const parts = [1_001_001, 1_001_002]
    app = await startApp(PAGE, answers({
      plan: planFixture({ state: 'Frozen', tasks: [planTask(1, 'Whole'), ...parts.map(n => planTask(n, `Part ${n}`, { part_of: 1 }))] }),
      progress: [taskProgress(1), taskProgress(parts[0]!, first), taskProgress(parts[1]!)],
    }))
    const word = () => node(1)?.querySelector('[data-task-state]')?.textContent
    await until(() => word() !== undefined && word() !== 'Not read yet')
    expect(word()).toBe(words)
  })

  // The line under the plan's title.
  const standing = () => [...document.querySelectorAll<HTMLElement>('[data-plan-standing] a, [data-plan-standing] button')]

  it('says under the title how many tasks stand how, the worst first, each opening its task', async () => {
    const a = (app = await startApp(PAGE, answers({ plan: begun, progress: [
      taskProgress(1, { done: true, state: 'committed' }), taskProgress(2), taskProgress(3, { state: 'running' }),
      taskProgress(4, { state: 'failed' }), taskProgress(5, { state: 'failed' }),
    ] })))
    await until(() => standing().length > 0)
    expect(standing().map(entry => entry.textContent)).toEqual(['Failed: 2', 'Working: 1', 'Not started: 1', 'Done: 1'])

    // Two tasks failed: the press lists them, and each opens its own.
    await act(async () => standing()[0]?.click())
    const listed = () => [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')]
    await until(() => listed().length === 2)
    expect(listed().map(item => item.textContent)).toEqual(['T4 · Step 4', 'T5 · Step 5'])
    await act(async () => listed()[1]?.click())
    await until(() => a.button('Back to plan') !== undefined)
    expect(window.location.search).toContain('task=5')

    await act(async () => standing()[1]?.click())
    await until(() => window.location.search.includes('task=3'))
  })

  it('tells a done task that no longer holds, one that nothing proved and a proved one apart, the last alone green', async () => {
    const done = (task: number, extra: Parameters<typeof taskProgress>[1]) => taskProgress(task, { done: true, state: 'committed', ...extra })
    app = await startApp(PAGE, answers({ plan: begun, progress: [
      done(1, { stands_over: 'passed' }), done(2, { stands_over: 'passed', no_longer_holds: true }),
      done(3, { stands_over: 'proved_nothing' }), done(4, { stands_over: 'partly_proved' }), done(5, { stands_over: 'parts' }),
    ] }))
    await until(() => standing().length > 0)
    expect(standing().map(entry => entry.textContent)).toEqual(
      ['Done, but a check did not pass: 1', 'Done, not proved: 1', 'Done, partly proved: 1', 'Done: 2'])
    expect(standing().map(entry => entry.className.includes('success'))).toEqual([false, false, false, true])
    const progress = [...document.querySelectorAll('section[aria-label="Plan progress"] a')]
    expect(progress.map(mark => mark.outerHTML.includes('success'))).toEqual([true, false, false, false, true])
    expect(document.querySelector<HTMLElement>('[role="progressbar"] [class*="success"]')?.style.width).toBe('40%')
  })

  it('tells no standing it did not read', async () => {
    const a = (app = await startApp(PAGE, answers({ plan: begun, progress: () => Response.json(
      { code: 'STORAGE_UNAVAILABLE', message: 'progress is unavailable' }, { status: 500 },
    ) })))
    await until(() => a.text().includes('The progress could not be read.'))
    expect(standing()).toEqual([])
  })

  it('says the same in Arabic', async () => {
    const person: Person = { name: null, aylul_calls_me: null, language: 'ar', theme: 'system', updated_at: null }
    app = await startApp(PAGE, answers({ plan: begun, progress: begunProgress, person }), person)
    await until(() => marks().some(text => text.includes('لم تبدأ')))
    expect(marks().map(text => text.split(' · ').at(-1))).toEqual(
      ['تنتظر المراجعة', 'فشلت', 'أُوقفت', 'قطعتها إعادة التشغيل', 'لم تبدأ'])
  })

  it('tells progress still being read, progress that could not be read and progress read earlier apart', async () => {
    const refused = () => Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'progress is unavailable' }, { status: 500 })
    let refuseFirst = () => {}
    let answer: () => Response | Promise<Response> = () => new Promise<Response>(resolve => { refuseFirst = () => { resolve(refused()) } })
    const a = (app = await startApp(PAGE, answers({ plan: begun, progress: () => answer() })))
    await until(() => marks().length === 5)
    expect(marks().every(text => text.endsWith('Not read yet'))).toBe(true)
    expect(a.text()).toContain('Reading the progress…')
    expect(document.querySelector('[role="progressbar"]')?.hasAttribute('aria-valuenow')).toBe(false)

    refuseFirst()
    await until(() => marks().every(text => text.endsWith('Could not be read')))
    expect(a.text()).toContain('The progress could not be read.')
    expect(a.text()).not.toContain('Reading the progress…')

    answer = () => Response.json(begunProgress)
    await act(async () => a.button('Retry')?.click())
    await until(() => marks()[1]?.endsWith('Failed') === true)
    expect(a.text()).not.toContain('The progress could not be read.')

    answer = refused
    await act(async () => { await a.queryClient.refetchQueries({ queryKey: planProgressQuery('w1', 1).queryKey }) })
    await until(() => /As of .*\d/.test(a.text()))
    expect(marks()[1]).toMatch(/Failed$/)
  })

  it('an Arabic task title renders with dir auto', async () => {
    const title = 'شاشة تسجيل الدخول'
    const plan = planFixture({ tasks: [planTask(1, 'Schema'), planTask(2, title)] })
    const a = (app = await startApp(PAGE, answers({ plan })))
    await until(() => node(2) !== null)

    const element = [...(node(2)?.querySelectorAll('*') ?? [])].find((e) => e.textContent === title)
    expect(element?.getAttribute('dir')).toBe('auto')
    // Every text element in the node says so, not only the title.
    for (const text of node(2)?.querySelectorAll('p, span') ?? []) {
      expect(text.getAttribute('dir'), text.outerHTML).toBe('auto')
    }
    expect(a.container.textContent).toContain(title)
  })

  it('refits the graph when Inspect opens and closes, on the same canvas', async () => {
    // happy-dom lays nothing out: the test says when the canvas changed size.
    vi.stubGlobal('ResizeObserver', FakeResizeObserver)
    const a = (app = await startApp(PAGE, answers()))
    await until(() => node(2) !== null)
    const flow = a.container.querySelector('.react-flow')
    const canvas = a.container.querySelector('[data-plan-canvas]')
    if (flow === null || canvas === null) throw new Error('no graph was mounted')
    await act(async () => resize(canvas, 1100, 700))
    fits.length = 0

    const frame = () => act(() => new Promise(requestAnimationFrame))
    await act(async () => node(2)?.click())
    await until(() => a.container.querySelector('aside[aria-label="T2"]') !== null)
    // Opening the task focuses it once. The following fits belong only to
    // actual canvas resizes, rather than node initialization on replacement.
    expect(fits).toHaveLength(1)
    expect(fits[0]?.nodes).toEqual([{ id: 't2' }])
    fits.length = 0
    await act(async () => resize(canvas, 780, 700))
    await frame()
    // Centred on the task the person opened, at the zoom they had.
    expect(fits.at(-1)?.nodes).toEqual([{ id: 't2' }])
    expect(fits.at(-1)?.minZoom).toBe(fits.at(-1)?.maxZoom)

    await act(async () => a.button('Close')?.click())
    await until(() => a.container.querySelector('aside[aria-label="T2"]') === null)
    await act(async () => resize(canvas, 1100, 700))
    await frame()
    expect(fits).toHaveLength(2)
    // Never remounted: pan, zoom and selection survive.
    expect(a.container.querySelector('.react-flow')).toBe(flow)
    expect(a.container.querySelector('[data-plan-canvas]')).toBe(canvas)
  })

  it('a Workflow durable frame refetches the plan', async () => {
    const a = (app = await startApp(
      PAGE,
      answers({
        plan: inTurn(
          planFixture(),
          planFixture(),
          planFixture({ revision: 4, tasks: [...planFixture().tasks, planTask(3, 'Session timeout')] }),
        ),
      }),
    ))
    await until(() => node(2) !== null)
    await until(() => a.sources.length > 0)
    const stream = a.sources.findLast((s) => s.param('thread_id') === 't1')
    if (stream === undefined) throw new Error('no stream was opened')
    expect(stream.param('thread_id')).toBe('t1')

    await act(async () => stream.caughtUp(0))
    const reads = getsOfPlan(a)
    await act(async () =>
      stream.durable(1, 'WorkflowEdited', null, {
        workflow_id: 'w1',
        version: 1,
        revision: 4,
        summary: 'Added T3',
        changed_tasks: [3],
      }),
    )
    await until(() => getsOfPlan(a) > reads)
    await until(() => node(3)?.textContent?.includes('Session timeout') === true)
  })

  it('heads a version with its writer and reason, and archives the plan', async () => {
    const v1 = planFixture({ id: 'w1', version: 1, state: 'Frozen' })
    const v2 = planFixture({
      id: 'w2',
      version: 2,
      previous: 'w1',
      written_by: {
        kind: 'planner',
        thread_id: 't1',
        thread_title: 'Web fixes',
        thread_removed: false,
        model: 'opus-5-5',
        harness: 'claude-code',
      },
      change_reason: 'the API changed',
    })
    const planVersions: PlanVersions = {
      plan_id: v2.plan_id,
      project_id: v2.project_id,
      state: 'Active',
      archived_at: null,
      versions: [
        {
          workflow_id: v1.id,
          version: v1.version,
          state: v1.state,
          title: v1.title,
          written_by: v1.written_by,
          change_reason: v1.change_reason,
          created_at: v1.created_at,
        },
        {
          workflow_id: v2.id,
          version: v2.version,
          state: v2.state,
          title: v2.title,
          written_by: v2.written_by,
          change_reason: v2.change_reason,
          created_at: v2.created_at,
        },
      ],
    }

    let planState = 'Active' as 'Active' | 'Archived'
    const routes = answers({
      plan: () => Response.json({ ...v2, plan_state: planState }),
    })
    routes['GET /api/workflows/w2'] = () => Response.json({ ...v2, plan_state: planState })
    routes['GET /api/plans/plan1'] = () =>
      Response.json({
        ...planVersions,
        state: planState,
        archived_at: planState === 'Archived' ? '2026-10-01T00:00:00Z' : null,
      })
    routes['POST /api/plans/plan1/archive'] = async (req: Request) => {
      await req.json()
      planState = 'Archived'
      return Response.json({ ...planVersions, state: 'Archived', archived_at: '2026-10-01T00:00:00Z' })
    }

    const a = (app = await startApp('/projects/p1/workflows/w2', routes))
    await until(() => a.text().includes('the API changed'))

    expect(a.text()).toContain('v2 · from Web fixes · opus-5-5 · Claude Code')
    expect(a.text()).toContain('the API changed')
    expect(a.button('Approve')).toBeDefined()

    const archiveBtn = a.button('Archive')
    expect(archiveBtn).toBeDefined()
    await act(async () => archiveBtn?.click())

    await until(() => a.calls.includes('POST /api/plans/plan1/archive'))
    const lastBody = a.bodies.at(-1) as { command_id: string }
    expect(lastBody.command_id).toMatch(/^[0-9a-f-]{36}$/)

    await until(() => a.text().includes('Archived · read only'))
    expect(a.button('Approve')).toBeUndefined()
  })

  const pin = (id: string, extra: Partial<ElementPin> = {}): ElementPin => ({ id, revision: 2, action: 'create', file: 'src/db/sessions.rs', symbol_id: 'Session', ...extra })
  const pinned = (pins: ElementPin[]) => planFixture({
    tasks: [planTask(1, 'Schema', { contract: { elements: pins } }), planTask(2, 'Login screen')],
  })
  const sessions: ElementView = {
    element: { id: 'E2', revision: 2, project_id: 'p1', part_id: 'web', outcomes: [], deleted: false, written_by: 't1', created_at: 'x',
      content: { kind: 'table', name: 'sessions', purpose: 'p', columns: [] } },
    state: { element_id: 'E2', state: 'planned', behind: false, built_revision: null, done: [], planned: [] },
  }

  it('the_inspect_panel_lists_pinned_elements_by_name', async () => {
    const a = (app = await startApp(PAGE, { ...answers({ plan: pinned([pin('E2')]) }), 'GET /api/projects/p1/elements': [sessions] }))
    await until(() => node(1) !== null)
    await act(async () => node(1)?.click())
    await until(() => a.container.querySelector('aside[aria-label="T1"]') !== null)
    const section = () => [...a.container.querySelectorAll('aside[aria-label="T1"] section')].find((item) => item.querySelector('h3')?.textContent === 'Tables and screens')
    await until(() => section()?.textContent?.includes('E2 r2 · sessions · create · src/db/sessions.rs · Session') === true)
    expect(section()!.textContent).toContain('1')
    expect(a.calls.filter((call) => call === 'GET /api/projects/p1/elements')).toHaveLength(1)
  })

  it('a_pin_whose_element_is_not_read_shows_its_id', async () => {
    const a = (app = await startApp(PAGE, { ...answers({ plan: pinned([pin('E7', { symbol_id: null })]) }), 'GET /api/projects/p1/elements': [sessions] }))
    await until(() => node(1) !== null)
    await act(async () => node(1)?.click())
    await until(() => a.calls.includes('GET /api/projects/p1/elements'))
    await until(() => a.container.querySelector('aside[aria-label="T1"]')?.textContent?.includes('E7 r2 · create · src/db/sessions.rs') === true)
    expect(a.container.querySelector('aside[aria-label="T1"]')!.textContent).not.toContain('sessions ·')
  })

  it('a task without pins reads no elements', async () => {
    const a = (app = await startApp(PAGE, answers()))
    await until(() => node(1) !== null)
    await act(async () => node(1)?.click())
    await until(() => a.container.querySelector('aside[aria-label="T1"]') !== null)
    expect(a.calls).not.toContain('GET /api/projects/p1/elements')
    expect(a.container.querySelector('aside[aria-label="T1"]')!.textContent).not.toContain('Tables and screens')
  })
})

describe('delivery links', () => {
  const delivery = (extra: Partial<NonNullable<Plan['delivery']>> = {}): NonNullable<Plan['delivery']> => ({
    map_revision: 1, outcomes: [], parts: [], task_parts: [], tasks: [], approval_missing: [], ...extra,
  })

  it('a draft missing an outcome is not called unblocked, links to Roadmap, and the saved link replaces it after a refresh', async () => {
    let current = planFixture({ delivery: delivery({ approval_missing: ['outcome'] }) })
    const a = (app = await startApp(PAGE, answers({
      plan: () => Response.json(current), plans: [planListing(current)],
    })))
    await until(() => a.button('Approve') !== undefined)
    const link = [...a.container.querySelectorAll('a')].find((l) => l.textContent === 'Link a roadmap outcome')
    expect(link?.getAttribute('href')).toBe('/projects/p1/workspace?view=roadmap')
    expect(a.button('Approve')?.disabled).toBe(false)
    expect(a.text()).toContain('Before it can be approved:')
    expect(a.text()).not.toContain('Nothing blocks approval.')

    current = planFixture({
      revision: 4,
      delivery: delivery({ outcomes: [{ outcome_id: 'o1', title: 'People sign in' }] }),
    })
    const source = a.sources.find((s) => new URL(s.url).pathname === '/api/projects/p1/events')
    if (source === undefined) throw new Error('the project stream was not opened')
    await act(async () => {
      source.caughtUp(0)
      source.durable(1, 'ProjectDesignChanged', null, { project_id: 'p1' })
    })
    await until(() => a.text().includes('People sign in'))
    const outcome = [...a.container.querySelectorAll('a')].find((l) => l.textContent === 'People sign in')
    expect(outcome?.getAttribute('href')).toBe('/projects/p1/workspace?view=roadmap&outcome=o1')
    expect(a.text()).not.toContain('Link a roadmap outcome')
    expect(a.text()).toContain('Nothing blocks approval.')
  })

  it('links a draft missing an outcome to one picked on the plan page', async () => {
    const current = planFixture({ delivery: delivery({ approval_missing: ['outcome'] }) })
    const outcome = { id: 'o1', revision: 1, parent: null, ordinal: 0,
      content: { title: 'People sign in', intended_result: '', acceptance: [] } }
    const a = (app = await startApp(PAGE, {
      ...answers({ plan: () => Response.json(current), plans: [planListing(current)] }),
      'GET /api/projects/p1/design/outcomes': { items: [outcome], next: null, revision: 3 },
      'POST /api/projects/p1/design/edits': () => Response.json({ revision: 4 }),
    } as never))
    await until(() => a.button('Link') !== undefined)
    const picker = a.container.querySelector('select[aria-label="Roadmap outcome"]') as HTMLSelectElement | null
    expect([...(picker?.options ?? [])].map(o => o.textContent)).toContain('People sign in')
    await act(async () => {
      picker!.value = 'o1'
      picker!.dispatchEvent(new Event('change', { bubbles: true }))
    })
    await act(async () => a.button('Link')?.click())
    await until(() => a.calls.includes('POST /api/projects/p1/design/edits'))
    expect(a.bodies.at(-1)).toMatchObject({
      expected_revision: 3, command_id: expect.any(String),
      ops: [{ kind: 'PlanLinkPut', anchor: { kind: 'Outcome', id: 'o1' }, plan: current.plan_id }],
    })
  })
})
