// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, describe, expect, it } from 'vitest'
import { ApiError } from '@/api/error'
import type { Person } from '@/api/person'
import type { DesignElement } from '@/api/project-state'
import { type Attempt, type AttemptBrief, type TaskRun, taskRunQuery } from '@/api/runs'
import {
  agentEntry, attemptChecksFixture, attemptFixture, planFixture, planTask, planUsageFixture, runningOperation, taskProgress, userEntry,
} from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type TestApp, startApp, typeInto, until } from '@/test/test-app'

const PAGE = '/projects/p1/workflows/w1/versions/1/tasks/1'

let app: TestApp | null = null
afterEach(() => {
  app?.unmount()
  app = null
})

const attempt = (extra: Partial<Attempt> = {}) => attemptFixture({ effort: 'high', ...extra })

function taskRun(extra: Partial<TaskRun> = {}): TaskRun {
  return {
    task: 1, author_waiting: false, confirmation: null, done: false, done_at: null, done_by: null, stands_over: null,
    no_longer_holds: false, done_reason: null, latest: null, needs: [],
    start: { clash: [], allowed: true, code: null, reason: null },
    executor: { harness: 'claude-code', model: 'fake-large', effort: 'high', chosen_at: 'now', chosen_by: 'planner' },
    ...extra,
  }
}

function click(element: HTMLElement | undefined): Promise<void> {
  return act(async () => { element?.click() })
}

function modelInput(): HTMLSelectElement {
  return document.querySelector<HTMLSelectElement>('select[aria-label="Executor model"]')!
}

function pick(label: string, value: string): Promise<void> {
  const select = document.querySelector<HTMLSelectElement>(`select[aria-label="${label}"]`)!
  return act(async () => {
    select.value = value
    select.dispatchEvent(new Event('change', { bubbles: true }))
  })
}

describe('the task page', () => {
  it('uses the timed usage of each attempt and labels an incomplete read', async () => {
    const spent = { tokens: { input: 200, output: 107_500, cache_read: 300, cache_write: 0 }, tool_calls: 2 }
    const a = (app = await startApp(PAGE, answers({
      attempts: [attempt({ id: 'a2', number: 2 }), attempt({ state: 'committed' })],
      planUsage: planUsageFixture({ tasks: [{ task: 1, attempts: [
        { attempt_id: 'a1', number: 1, partial: false, spent, work_seconds: 292,
          check_wait_seconds: 2, check_seconds: 4 },
        { attempt_id: 'a2', number: 2, partial: true, spent: { tokens: null, tool_calls: null },
          work_seconds: null, check_wait_seconds: null, check_seconds: null },
      ] }] }),
    })))
    await until(() => a.button('Report') !== undefined)
    await click(a.button('Report'))
    const usage = (id: string) => a.container.querySelector(`#attempt-${id}`)?.textContent ?? ''
    await until(() => usage('a1').includes('107.5k out'))
    expect(usage('a1')).toContain('4m 52s work')
    expect(usage('a1')).toContain('checks waited 2s, ran 4s')
    expect(usage('a2')).toContain('Tokens unknown')
    expect(usage('a2')).toContain('so far')
    expect(usage('a2')).not.toContain('107.5k out')
  })

  it('shows_reported_and_confirmed_checks_with_output_on_request', async () => {
    const committed = attempt({ state: 'committed', commit: 'abc123' })
    const routes = answers({ taskRun: taskRun({ latest: committed }), attempts: [committed] })
    routes['GET /api/attempts/a1/checks'] = attemptChecksFixture('passed', [{
      for_task: 1, id: 'count', by_shadows: false, run: ['go', 'test', './internal/service/...'], folder: '.',
      reported: 'not_run', reported_note: 'Shared build was busy', outcome: 'passed', matches: false,
      proved_nothing: false, checked_commit: 'same',
      exit_code: 0, head_before: 'abc123', head_after: 'abc123', output: '<b>PASS</b>',
      truncated: true, started_at: 'now', finished_at: 'later',
    }], { head: 'abc123' })
    const a = (app = await startApp(PAGE, routes))
    await until(() => a.button('Report') !== undefined)
    await click(a.button('Report'))
    await until(() => a.text().includes('Confirmed: passed'))
    expect(a.text()).toContain('Reported: not run')
    expect(a.text()).toContain('Mismatch')
    expect(a.text()).toContain('Shared build was busy')
    expect(a.text()).toContain('Exit code: 0')
    expect(a.text()).toContain('HEAD before: abc123')
    expect(a.text()).not.toContain('<b>PASS</b>')
    await click(a.button('Show output'))
    expect(a.text()).toContain('<b>PASS</b>')
    expect(a.text()).toContain('Output truncated')
    expect(document.querySelector('[aria-label="Check output"] b')).toBeNull()
    await click(a.button('Hide output'))
    expect(a.text()).not.toContain('<b>PASS</b>')
  })

  it('shows_the_contract_check_as_shadows_own_without_command_or_reported', async () => {
    const committed = attempt({ state: 'committed', commit: 'abc123' })
    const routes = answers({ taskRun: taskRun({ latest: committed }), attempts: [committed] })
    routes['GET /api/attempts/a1/checks'] = attemptChecksFixture('not_passed', [{
      for_task: 3, id: 'contract', by_shadows: true, run: [], reported: null, matches: null, outcome: 'failed',
      proved_nothing: false, checked_commit: 'same',
      output: 'T3 promises refresh_token in backend/auth/service.py; the code does not have it.',
      truncated: false, started_at: 'now', finished_at: 'later',
    }])
    const a = (app = await startApp(PAGE, routes))
    await until(() => a.button('Report') !== undefined)
    await click(a.button('Report'))
    await until(() => a.text().includes('Confirmed: failed'))
    expect(a.text()).toContain('T3 · Contract')
    expect(a.text()).not.toContain('Reported')
    expect(a.text()).not.toContain('Mismatch')
    expect(document.querySelector('p.font-mono')).toBeNull()
    await click(a.button('Show output'))
    expect(a.text()).toContain('T3 promises refresh_token in backend/auth/service.py; the code does not have it.')
  })

  it('a_check_named_contract_that_shadows_does_not_run_is_an_ordinary_check', async () => {
    const committed = attempt({ state: 'committed', commit: 'abc123' })
    const routes = answers({ taskRun: taskRun({ latest: committed }), attempts: [committed] })
    routes['GET /api/attempts/a1/checks'] = attemptChecksFixture('not_passed', [{
      for_task: 2, id: 'contract', by_shadows: false, run: ['npm', 'run', 'contract'], reported: 'passed',
      proved_nothing: false, checked_commit: 'same',
      matches: false, outcome: 'failed', truncated: false, started_at: 'now', finished_at: 'later',
    }])
    const a = (app = await startApp(PAGE, routes))
    await until(() => a.button('Report') !== undefined)
    await click(a.button('Report'))
    await until(() => a.text().includes('Confirmed: failed'))
    expect(a.text()).toContain('T2 · contract')
    expect(a.text()).not.toContain('T2 · Contract')
    expect(a.text()).toContain('Reported: passed')
    expect(a.text()).toContain('Mismatch')
    expect(document.querySelector('p.font-mono')?.textContent).toBe('npm run contract')
  })

  it('refreshes_unfinished_checks_and_keeps_cached_results_visible', async () => {
    const committed = attempt({ state: 'committed', commit: 'abc123' })
    let finished = false
    const routes = answers({ taskRun: taskRun({ latest: committed }), attempts: [committed] })
    routes['GET /api/attempts/a1/checks'] = () => Response.json(attemptChecksFixture(finished ? 'passed' : 'waiting', [{
      for_task: 1, id: 'count', by_shadows: false, run: ['go', 'test'], reported: 'passed',
      proved_nothing: finished ? false : null, checked_commit: finished ? 'same' : null, outcome: finished ? 'passed' : null, truncated: false, finished_at: finished ? 'now' : null,
    }]))
    const a = (app = await startApp(PAGE, routes))
    await until(() => a.button('Report') !== undefined)
    await click(a.button('Report'))
    await until(() => a.text().includes('Confirmed: pending'))
    finished = true
    const project = a.sources.find(source => source.url.includes('/projects/'))!
    act(() => project.caughtUp(0))
    act(() => project.durable(1, 'TaskProgressChanged', null, { project_id: 'p1', workflow_id: 'w1', version: 1, task: 1, attempt_id: 'a1' }))
    expect(a.text()).toContain('Reported: passed')
    await until(() => a.text().includes('Confirmed: passed'))
    expect(a.text()).not.toContain('Reading the checks')
  })

  it('labels_returns_by_checks_without_calling_them_planner_additions', async () => {
    const returned = attempt({ origin: 'checks', addition: 'Fix the failed check.', state: 'committed' })
    const a = (app = await startApp(PAGE, answers({ attempts: [returned] })))
    await until(() => a.button('Report') !== undefined)
    await click(a.button('Report'))
    await until(() => a.text().includes('Attempt 1'))
    expect(a.text()).toContain('Returned by checks')
    expect(a.text()).not.toContain("Carried on with the Planner's addition")
  })

  it('sends_and_displays_cores_completion_reason_after_a_refusal', async () => {
    let current = taskRun()
    const a = (app = await startApp(PAGE, answers({
      taskRun: () => Response.json(current),
      markDone: async (request: Request) => {
        const body = await request.json() as { reason?: string }
        if (!body.reason) return Response.json({ code: 'checks_not_passed', reason: 'Checks need a reason.' }, { status: 409 })
        current = taskRun({ done: true, done_reason: body.reason })
        return Response.json(current)
      },
    })))
    await until(() => a.button('Mark done') !== undefined)
    await click(a.button('Mark done'))
    await until(() => a.text().includes('Checks need a reason.'))
    const input = document.querySelector<HTMLTextAreaElement>('[aria-label="Completion reason"]')!
    typeInto(input, 'Accepted after manual review.')
    await click(a.button('Mark done'))
    await until(() => a.button('Mark not done') !== undefined)
    expect(a.bodies).toContainEqual(expect.objectContaining({ done: true, reason: 'Accepted after manual review.' }))
    expect(a.text()).toContain('Accepted after manual review.')
  })

  it('keeps_a_lost_done_command_until_the_reason_changes', async () => {
    let tries = 0
    const a = (app = await startApp(PAGE, answers({ markDone: () => {
      tries += 1
      throw new TypeError('network down')
    } })))
    await until(() => a.button('Mark done') !== undefined)
    const input = document.querySelector<HTMLTextAreaElement>('[aria-label="Completion reason"]')!
    typeInto(input, 'Reviewed')
    await click(a.button('Mark done'))
    await until(() => tries === 1 && a.text().includes('not reachable'))
    await click(a.button('Mark done'))
    await until(() => tries === 2 && !a.button('Mark done')!.hasAttribute('disabled'))
    typeInto(input, 'Reviewed again')
    await click(a.button('Mark done'))
    await until(() => tries === 3)
    const sent = a.bodies.filter((b) => typeof b === 'object' && b !== null && 'done' in b) as unknown as { command_id: string }[]
    expect(sent).toHaveLength(3)
    expect(sent[1]!.command_id).toBe(sent[0]!.command_id)
    expect(sent[2]!.command_id).not.toBe(sent[1]!.command_id)
  })

  it('shows_a_check_read_refusal_without_hiding_the_report', async () => {
    const committed = attempt({ state: 'committed', report: 'Executor report remains visible' })
    const routes = answers({ attempts: [committed] })
    routes['GET /api/attempts/a1/checks'] = () => Response.json({ code: 'NOT_FOUND', message: 'Attempt no longer exists' }, { status: 404 })
    const a = (app = await startApp(PAGE, routes))
    await until(() => a.button('Report') !== undefined)
    await click(a.button('Report'))
    await until(() => a.text().includes('Attempt no longer exists'))
    expect(a.text()).toContain('Executor report remains visible')
    expect(a.text()).not.toContain('Reading the checks')
  })

  it('saves_the_choice_and_starts_without_sending_a_model', async () => {
    let current = taskRun()
    const routes = answers({
      taskRun: () => Response.json(current),
      startAttempt: () => {
        current = taskRun({ latest: attempt({ model: 'fake-small' }), start: { clash: [], allowed: false, code: 'task_busy', reason: 'running' } })
        return Response.json(current.latest, { status: 201 })
      },
    })
    routes['PUT /api/workflows/w1/versions/1/tasks/1/executor'] = async (request: Request) => {
      const { harness, model, effort } = await request.json() as NonNullable<TaskRun['executor']>
      current = taskRun({ executor: { harness, model, effort, chosen_by: 'person', chosen_at: 'now' } })
      return Response.json(current.executor)
    }
    const a = (app = await startApp(PAGE, routes))
    await until(() => modelInput() !== null && !modelInput().disabled)
    expect(modelInput().value).toBe('fake-large')
    await pick('Executor model', 'fake-small')
    expect(a.button('Save executor')!.hasAttribute('disabled')).toBe(true)
    await pick('Executor effort', 'low')
    await click(a.button('Save executor'))
    await until(() => a.text().includes('Chosen by you') && !a.button('Start')!.hasAttribute('disabled'))
    await click(a.button('Start'))
    await until(() => a.button('Stop') !== undefined)
    expect(a.bodies).toContainEqual(expect.objectContaining({ harness: 'claude-code', model: 'fake-small', effort: 'low' }))
    expect(a.bodies.at(-1)).toEqual({ command_id: expect.any(String) })
    expect(a.text()).toContain('Working')
  })

  it('keeps the saved choice through a lost save and renders the backend refusal on retry', async () => {
    let saves = 0
    const routes = answers()
    routes['PUT /api/workflows/w1/versions/1/tasks/1/executor'] = () => {
      if (++saves === 1) throw new TypeError('network down')
      return Response.json({ code: 'executor_not_offered', reason: 'That model was removed.' }, { status: 409 })
    }
    const a = (app = await startApp(PAGE, routes))
    await until(() => modelInput() !== null && !modelInput().disabled)
    await pick('Executor model', 'fake-tiny')
    expect(document.querySelector('[aria-label="Executor effort"]')).toBeNull()
    await click(a.button('Save executor'))
    await until(() => a.text().includes('not reachable') && a.button('Save executor')?.disabled === false)
    await click(a.button('Save executor'))
    await until(() => a.text().includes('That model was removed.'))
    expect(a.text()).toContain('Saved: Claude Code · fake-large')
    expect(modelInput().value).toBe('fake-tiny')
    expect(a.bodies).toHaveLength(2)
    expect(a.bodies[0]).toMatchObject({ model: 'fake-tiny', effort: null, command_id: expect.any(String) })
    expect(a.bodies[1]).toEqual(a.bodies[0])
  })

  it('refreshes the choice after the Planner saves and shows the attempt settings separately', async () => {
    let current = taskRun({ executor: null, start: { clash: [], allowed: false, code: 'no_executor_choice', reason: 'Choose an executor.' } })
    const a = (app = await startApp(PAGE, answers({ taskRun: () => Response.json(current) })))
    await until(() => a.text().includes('No executor chosen yet'))
    expect(a.button('Start')?.disabled).toBe(true)
    expect(a.text()).toContain('Choose an executor.')
    const source = a.sources.find(item => item.url.includes('/api/projects/p1/'))!
    await act(async () => source.caughtUp(0))
    current = taskRun({ latest: attempt({ harness: 'codex', model: 'other-run', effort: 'low' }) })
    await act(async () => source.durable(1, 'TaskExecutorChosen', null, { project_id: 'p1', plan_id: 'plan1', task: 1 }))
    await until(() => a.text().includes('Chosen by the Planner'))
    await click(a.button('Run'))
    await until(() => a.text().includes('other-run'))
    expect(a.text()).toContain('codex')
  })

  it('the_executor_line_names_each_chooser', async () => {
    let current = taskRun()
    const a = (app = await startApp(PAGE, answers({ taskRun: () => Response.json(current) })))
    await until(() => a.text().includes('Chosen by the Planner'))
    const source = a.sources.find(item => item.url.includes('/api/projects/p1/'))!
    await act(async () => source.caughtUp(0))
    for (const [seq, chosen_by, words] of [[1, 'person', 'Chosen by you'], [2, 'external', 'Chosen by an external agent']] as const) {
      current = taskRun({ executor: { harness: 'claude-code', model: 'fake-large', effort: 'high', chosen_at: 'now', chosen_by } })
      await act(async () => source.durable(seq, 'TaskExecutorChosen', null, { project_id: 'p1', plan_id: 'plan1', task: 1 }))
      await until(() => a.text().includes(words))
    }
  })

  it('start_shows_running_while_core_opens_the_session',async () => {
    let current = taskRun({ latest: attempt({ state: 'stopped', ended_at: '2026-11-08T10:05:00Z' }) })
    const held: { answer?: () => void } = {}
    const a = (app = await startApp(PAGE, answers({
      taskRun: () => Response.json(current),
      startAttempt: () => {
        current = taskRun({ latest: attempt({ id: 'a2', number: 2 }), start: { clash: [], allowed: false, code: 'task_busy', reason: 'running' } })
        return new Promise<Response>((resolve) => { held.answer = () => resolve(Response.json(current.latest, { status: 201 })) })
      },
    })))
    await until(() => a.text().includes('Stopped'))
    const source = a.sources.find(item => item.url.includes('/api/projects/p1/'))!
    await act(async () => source.caughtUp(0))
    await click(a.button('Try again'))
    await act(async () => source.durable(1, 'TaskProgressChanged', null, { project_id: 'p1', workflow_id: 'w1', version: 1, task: 1, attempt_id: 'a2' }))
    await until(() => a.text().includes('Working') && a.button('Stop') !== undefined)
    expect(a.text()).not.toContain('Stopped')
    await act(async () => { held.answer?.() })
  })

  it('start_is_disabled_with_the_waiting_tasks', async () => {
    const a = (app = await startApp(PAGE, answers({
      taskRun: taskRun({
        needs: [{ task: 2, title: 'Login screen', done: false }, { task: 3, title: 'Mail', done: true }],
        start: { clash: [], allowed: false, code: 'waiting', reason: 'T2 is not done yet.' },
      }),
    })))
    await until(() => a.button('Start') !== undefined)
    expect(a.button('Start')?.disabled).toBe(true)
    expect(a.text()).toContain('T2 is not done yet.')
    expect(a.text()).toContain('T2 Login screen')
    expect(document.querySelectorAll('[aria-label="done"]')).toHaveLength(1)
  })

  it('stop_shows_stopped', async () => {
    let current = taskRun({ latest: attempt() })
    const a = (app = await startApp(PAGE, answers({
      taskRun: () => Response.json(current),
      stopAttempt: () => {
        current = taskRun({ latest: attempt({ state: 'stopped', ended_at: '2026-11-08T10:05:00Z' }) })
        return Response.json(current.latest)
      },
    })))
    await until(() => a.button('Stop') !== undefined)
    await click(a.button('Stop'))
    const dialog = () => document.querySelector<HTMLElement>('[role="dialog"]')
    await until(() => dialog()?.textContent?.includes('Keep running') === true)
    const action = (name: string) => [...dialog()!.querySelectorAll('button')].find(b => b.textContent === name)
    await click(action('Keep running'))
    await until(() => !dialog())
    expect(a.calls.filter(c => c.endsWith('/stop'))).toHaveLength(0)
    await click(a.button('Stop'))
    await until(() => dialog() != null)
    await click(action('Stop'))
    await until(() => a.button('Try again') !== undefined)
    expect(a.text()).toContain('Stopped')
    expect(a.calls.filter(c => c.endsWith('/stop'))).toHaveLength(1)
  })

  it('keeps a saved clash until the person confirms starting without the copy', async () => {
    const latest = attempt({ state: 'stopped', saved: {
      saved_at: 'now', restored_at: null, skipped: false, files: [{ path: 'web/a', state: 'cleaned' }],
    } })
    const routes = answers({ taskRun: taskRun({ latest, start: { allowed: false, code: 'saved_clash',
      reason: 'Files conflict', clash: [{ path: 'web/a', why: 'changed' }] } }), attempts: [latest] })
    const a = (app = await startApp(PAGE, routes))
    await until(() => a.button('Start without them') !== undefined)
    expect(a.text()).toContain('Changed in the folder')
    expect(a.text()).toContain('web/a')
    expect(a.text()).toContain('Saved: 1 file')
    const action = (name: string) => [...document.querySelectorAll<HTMLButtonElement>('[role="dialog"] button')].find(b => b.textContent === name)
    await click(a.button('Start without them'))
    await until(() => action('Cancel') !== undefined)
    await click(action('Cancel'))
    await until(() => action('Cancel') === undefined)
    expect(a.bodies).toHaveLength(0)
    await click(a.button('Start without them'))
    await until(() => action('Start without them') !== undefined)
    await click(action('Start without them'))
    await until(() => a.bodies.length === 1)
    expect(a.bodies[0]).toEqual({ command_id: expect.any(String), without_saved: true })
  })

  const clash: TaskRun['start'] = { allowed: false, code: 'saved_clash',
    reason: 'Files conflict', clash: [{ path: 'web/a', why: 'changed' }] }

  it('a_clash_is_read_again_until_it_clears', async () => {
    let reads = 0
    let current = taskRun({ latest: attempt({ state: 'stopped' }), start: clash })
    const a = (app = await startApp(PAGE, answers({ taskRun: () => { reads += 1; return Response.json(current) } })))
    await until(() => a.button('Start without them') !== undefined)
    current = taskRun({ latest: attempt({ state: 'stopped' }) })
    // No event and no focus: only the page's own read can see the cleaned folder.
    await until(() => a.button('Start without them') === undefined)
    expect(a.button('Try again')?.disabled).toBe(false)
    const before = reads
    await act(async () => { await new Promise((resolve) => setTimeout(resolve, 3500)) })
    expect(reads).toBe(before)
  }, 20_000)

  it('a_start_refused_by_a_clash_shows_only_the_clash_and_leaves_no_error', async () => {
    let current = taskRun({ latest: attempt({ state: 'stopped' }) })
    const a = (app = await startApp(PAGE, answers({
      taskRun: () => Response.json(current),
      startAttempt: () => {
        current = { ...current, start: clash }
        return Response.json({ code: 'saved_clash', reason: 'Saved files clash: web/a' }, { status: 409 })
      },
    })))
    await until(() => a.button('Try again')?.disabled === false)
    await click(a.button('Try again'))
    await until(() => a.button('Start without them') !== undefined)
    expect(a.text()).not.toContain('Saved files clash: web/a')
    current = taskRun({ latest: attempt({ state: 'stopped' }) })
    const source = a.sources.find(item => item.url.includes('/api/projects/p1/'))!
    await act(async () => source.caughtUp(0))
    await act(async () => source.durable(1, 'TaskProgressChanged', null, { project_id: 'p1', workflow_id: 'w1', version: 1, task: 1, attempt_id: 'a1' }))
    await until(() => a.button('Start without them') === undefined)
    expect(a.text()).not.toContain('Saved files clash: web/a')
  })

  it.each([
    ['stopped', true], ['interrupted', true], ['failed', true], ['running', false], ['committed', false],
  ] as const)('a_busy_task_whose_attempt_is_%s_says_it_is_finishing: %s', async (state, finishing) => {
    const reason = 'the task already has an attempt that can still write'
    const a = (app = await startApp(PAGE, answers({
      taskRun: taskRun({ latest: attempt({ state }), start: { clash: [], allowed: false, code: 'task_busy', reason } }),
    })))
    await until(() => modelInput() !== null)
    expect(a.text().includes('The attempt is finishing and its files are being set aside.')).toBe(finishing)
    // A running attempt offers Stop in place of Start, so it has no reason line.
    expect(a.text().includes(reason)).toBe(state === 'committed')
  })

  it('labels a restored save without promising another restore', async () => {
    const latest = attempt({ state: 'stopped', saved: {
      saved_at: 'then', restored_at: 'now', skipped: false, files: [{ path: 'web/a', state: 'cleaned' }],
    } })
    const a = (app = await startApp(PAGE, answers({taskRun: taskRun({latest}), attempts:[latest]})))
    await until(() => a.text().includes('1 file put back'))
    expect(a.text()).not.toContain('Restore on the next start')
  })

  it('a_refused_start_shows_cores_reason_and_keeps_the_model', async () => {
    let reads = 0
    const a = (app = await startApp(PAGE, answers({
      taskRun: () => { reads += 1; return Response.json(taskRun()) },
      startAttempt: () => Response.json({ code: 'dirty_scope', reason: 'backend/ has uncommitted changes.' }, { status: 409 }),
    })))
    await until(() => modelInput() !== null)
    await click(a.button('Start'))
    await until(() => a.text().includes('backend/ has uncommitted changes.'))
    expect(modelInput().value).toBe('fake-large')
    await until(() => reads > 1)
  })

  type Hunk = { path: string; old_start: number | null; new_start: number | null; lines: { op: string; text: string }[] }

  function diffPage(
    files: { path: string; added: number; removed: number; hunks: Hunk[] }[],
    file: (path: string) => Response,
  ) {
    return startApp(PAGE, {
      ...answers({
        taskRun: taskRun({ latest: attempt({ state: 'committed', commit: 'abc123' }) }),
        attemptDiff: files.map((f) => ({ ...f, patch: '' })),
      }),
      'GET /api/attempts/a1/files': (request: Request) => file(new URL(request.url).searchParams.get('path') ?? ''),
    })
  }

  async function openDiff(a: TestApp): Promise<void> {
    await until(() => a.button('Diff') !== undefined)
    await click(a.button('Diff'))
  }

  it('diff_opens_the_first_file_and_switches_on_click', async () => {
    const a = (app = await diffPage(
      [
        { path: 'backend/a.php', added: 1, removed: 0, hunks: [] },
        { path: 'web/b.ts', added: 1, removed: 0, hunks: [] },
      ],
      (path) => Response.json({ path, text: path === 'web/b.ts' ? 'second file line\n' : 'first file line\n', cut: false }),
    ))
    await openDiff(a)
    await until(() => a.text().includes('first file line'))
    expect(a.text()).not.toContain('second file line')
    const counts = a.button('Show diff for web/b.ts')!.querySelectorAll('span[dir="ltr"]')
    expect(Array.from(counts, count => count.textContent)).toEqual(expect.arrayContaining(['+1', '-0']))
    await click(a.button('Show diff for web/b.ts'))
    await until(() => a.text().includes('second file line'))
    expect(a.text()).not.toContain('first file line')
  })

  it('diff_file_sections_can_collapse_and_open_another_file', async () => {
    const a = app = await diffPage([
      { path: 'first.go', added: 1, removed: 0, hunks: [] },
      { path: 'second.go', added: 2, removed: 0, hunks: [] },
    ], path => Response.json({ path, text: `Contents of ${path}\n`, cut: false }))
    await openDiff(a)
    await until(() => a.text().includes('Contents of first.go'))
    const first = a.button('Hide diff for first.go')
    expect(first).toBeDefined()
    expect(first?.getAttribute('aria-expanded')).toBe('true')
    await click(first)
    expect(a.text()).not.toContain('Contents of first.go')
    expect(a.button('Show diff for first.go')?.getAttribute('aria-expanded')).toBe('false')
    await click(a.button('Show diff for second.go'))
    await until(() => a.text().includes('Contents of second.go'))
    expect(a.text()).not.toContain('Contents of first.go')
    await click(a.button('Show diff for first.go'))
    await until(() => a.text().includes('Contents of first.go'))
    expect(a.text()).not.toContain('Contents of second.go')
    expect(a.button('Show diff for second.go')?.getAttribute('aria-expanded')).toBe('false')
  })

  it('diff_shows_the_whole_file_with_its_changes_marked', async () => {
    const a = (app = await diffPage(
      [{
        path: 'a.txt', added: 1, removed: 1,
        hunks: [{
          path: 'a.txt', old_start: 2, new_start: 2,
          lines: [
            { op: 'context', text: 'two' },
            { op: 'remove', text: 'old three' },
            { op: 'add', text: 'new three' },
            { op: 'context', text: 'four' },
          ],
        }],
      }],
      (path) => Response.json({ path, text: 'one\ntwo\nnew three\nfour\nfive\n', cut: false }),
    ))
    await openDiff(a)
    await until(() => a.text().includes('five'))
    const rows = [...document.querySelectorAll('[data-diff], div.flex.min-w-max')]
    const lines = rows.map((row) => [...row.children].map((c) => c.textContent))
    expect(lines).toEqual([
      ['1', '', 'one'], ['2', '', 'two'], ['', '-', 'old three'],
      ['3', '+', 'new three'], ['4', '', 'four'], ['5', '', 'five'],
    ])
    expect(document.querySelector('[data-diff="add"]')?.textContent).toContain('new three')
    expect(document.querySelector('[data-diff="remove"]')?.textContent).toContain('old three')
  })

  it('diff_shows_no_text_for_a_deleted_file_with_its_hunks', async () => {
    const a = (app = await diffPage(
      [{
        path: 'gone.txt', added: 0, removed: 2,
        hunks: [{ path: 'gone.txt', old_start: 1, new_start: 0, lines: [{ op: 'remove', text: 'first gone' }, { op: 'remove', text: 'second gone' }] }],
      }],
      (path) => Response.json({ path, text: null, cut: false }),
    ))
    await openDiff(a)
    await until(() => a.text().includes('No text to show'))
    expect(document.querySelectorAll('[data-diff="remove"]')).toHaveLength(2)
    expect(a.text()).toContain('first gone')
    expect(a.text()).toContain('second gone')
  })

  it('diff_says_when_core_shortened_the_file', async () => {
    const a = (app = await diffPage(
      [{ path: 'big.txt', added: 0, removed: 0, hunks: [] }],
      (path) => Response.json({ path, text: 'keep\n', cut: true }),
    ))
    await openDiff(a)
    await until(() => a.text().includes('Core shortened this file; the rest is not shown.'))
    expect(a.text()).toContain('keep')
  })

  it('diff_shows_cores_refusal_in_the_file_area', async () => {
    const a = (app = await diffPage(
      [
        { path: 'a.txt', added: 0, removed: 0, hunks: [] },
        { path: 'b.txt', added: 0, removed: 0, hunks: [] },
      ],
      () => Response.json({ code: 'NOT_FOUND', message: 'No such file at that commit.' }, { status: 404 }),
    ))
    await openDiff(a)
    await until(() => a.text().includes('No such file at that commit.'))
    expect(a.button('Hide diff for a.txt')).toBeDefined()
    expect(a.button('Show diff for b.txt')).toBeDefined()
  })

  it('a_committed_task_waits_for_the_planners_judgment', async () => {
    let current = taskRun({
      latest: attempt({ state: 'committed', commit: 'abc123' }),
      start: { clash: [], allowed: false, code: 'task_busy', reason: 'the Planner is judging' },
    })
    const a = (app = await startApp(PAGE, answers({ taskRun: () => Response.json(current) })))
    await until(() => a.text().includes("Waiting for the Planner's judgment"))
    current = { ...current, done: true, done_at: '2026-11-11T10:00:00Z' }
    const source = a.sources.find(item => item.url.includes('/api/projects/p1/'))!
    await act(async () => source.caughtUp(0))
    await act(async () => source.durable(1, 'TaskProgressChanged', null, { project_id: 'p1', workflow_id: 'w1', version: 1, task: 1, attempt_id: 'a1' }))
    await until(() => !a.text().includes("Waiting for the Planner's judgment"))
    expect(a.text()).toContain('Done')
  })

  it('a_result_waiting_for_its_author_says_so', async () => {
    const a = (app = await startApp(PAGE, answers({
      taskRun: taskRun({ latest: attempt({ state: 'committed', commit: 'abc123' }), author_waiting: true }),
    })))
    await until(() => a.text().includes('Result waits for its external author'))
    expect(a.text()).toContain('It is judged when the agent that wrote this plan waits again.')
  })

  it('names_one_judge_of_a_result_and_none_once_the_task_is_done', async () => {
    const start = { clash: [], allowed: false, code: 'task_busy', reason: 'the task already has an attempt that can still write' }
    const waits = { latest: attempt({ state: 'committed', commit: 'abc123' }), author_waiting: true, start }
    let a = (app = await startApp(PAGE, answers({ taskRun: taskRun(waits) })))
    await until(() => a.text().includes('Result waits for its external author'))
    expect(a.text()).not.toContain("Waiting for the Planner's judgment")
    a.unmount()

    // The person judged it; that its author has yet to hear so holds nothing up.
    a = app = await startApp(PAGE, answers({ taskRun: taskRun({ ...waits, done: true, done_at: '2026-11-08T11:00:00Z' }) }))
    await until(() => a.button('Mark not done') !== undefined)
    expect(a.text()).not.toContain('Result waits for its external author')
  })

  it('the_waiting_line_goes_when_the_stream_reports_the_acknowledgement', async () => {
    let current = taskRun({ latest: attempt({ state: 'committed', commit: 'abc123' }), author_waiting: true })
    const a = (app = await startApp(PAGE, answers({ taskRun: () => Response.json(current) })))
    await until(() => a.text().includes('Result waits for its external author'))
    current = { ...current, author_waiting: false }
    const source = a.sources.find(item => item.url.includes('/api/projects/p1/'))!
    await act(async () => source.caughtUp(0))
    await act(async () => source.durable(1, 'TaskProgressChanged', null, { project_id: 'p1', workflow_id: 'w1', version: 1, task: 1, attempt_id: 'a1' }))
    await until(() => !a.text().includes('Result waits for its external author'))
  })

  it('a_task_stopped_on_the_cap_does_not_wait', async () => {
    let reads = 0
    const a = (app = await startApp(PAGE, answers({
      taskRun: () => {
        reads += 1
        return Response.json(taskRun({ latest: attempt({ state: 'committed', commit: 'abc123', addition: 'Finish the checks.' }) }))
      },
    })))
    await until(() => a.text().includes('Back to you'))
    const before = reads
    await act(async () => { await new Promise((resolve) => setTimeout(resolve, 2500)) })
    expect(a.text()).not.toContain("Waiting for the Planner's judgment")
    expect(a.text()).toContain("Stopped after the Planner's third addition; back to you")
    expect(a.button('Try again')?.disabled).toBe(false)
    expect(reads).toBe(before)
  })

  it('a_task_marked_done_does_not_wait', async () => {
    const a = (app = await startApp(PAGE, answers({
      taskRun: taskRun({ latest: attempt({ state: 'committed', commit: 'abc123' }), done: true }),
    })))
    await until(() => a.text().includes('Done'))
    expect(a.text()).not.toContain("Waiting for the Planner's judgment")
  })

  const confirmation = (state: NonNullable<TaskRun['confirmation']>['state']) =>
    ({ state, head: null, waiting_for: null, checked_commit: null })
  it.each([
    ['a commit nobody judged', { latest: attempt({ state: 'committed' }) }, 'Waits for review', 'تنتظر المراجعة'],
    ['a commit whose check did not pass', { latest: attempt({ state: 'committed' }), confirmation: confirmation('not_passed') },
      'A check did not pass', 'لم ينجح فحص'],
    ['a task done over a check that did not pass',
      { done: true, latest: attempt({ state: 'committed' }), confirmation: confirmation('not_passed') },
      'Done, but a check did not pass', 'مكتملة، ولم ينجح فحص'],
    ['a done task whose check failed in a later recheck',
      { done: true, stands_over: 'passed', no_longer_holds: true, latest: attempt({ state: 'committed' }) },
      'Done, but a check did not pass', 'مكتملة، ولم ينجح فحص'],
    ['a task done over checks that proved nothing', { done: true, stands_over: 'proved_nothing', latest: attempt({ state: 'committed' }) },
      'Done, not proved', 'مكتملة بلا إثبات'],
    ['a task the person marked with no commit', { done: true, stands_over: 'no_commit' }, 'Done, not proved', 'مكتملة بلا إثبات'],
    ['a task done over checks that proved only part', { done: true, stands_over: 'partly_proved', latest: attempt({ state: 'committed' }) },
      'Done, partly proved', 'مكتملة، وثبت بعضها'],
    ['a divided task whose own checks did not pass', { closing: { state: 'not_passed', checks: [] } },
      'A check did not pass', 'لم ينجح فحص'],
    ['an attempt a restart cut', { latest: attempt({ state: 'interrupted' }) }, 'Cut by a restart', 'قطعتها إعادة التشغيل'],
  ] satisfies [string, Partial<TaskRun>, string, string][])('the_header_names_%s_once_in_each_language', async (_name, extra, english, arabic) => {
    for (const [language, words] of [['en', english], ['ar', arabic]] as const) {
      const person: Person = { name: null, aylul_calls_me: null, language, theme: 'system', updated_at: null }
      const a = (app = await startApp(PAGE, answers({ taskRun: taskRun(extra), person }), person))
      await until(() => a.container.querySelector('header h1') !== null)
      const states = [...a.container.querySelectorAll('header [data-task-state]')]
      expect(states.map(state => state.textContent)).toEqual([words])
      // Only a task that is done, with nothing against it, wears the colour of success.
      expect(states[0]?.className).not.toContain('success')
      a.unmount()
      app = null
    }
  })

  it('the_header_tells_a_divided_task_by_its_parts', async () => {
    const parts = [1_001_001, 1_001_002]
    const a = (app = await startApp(PAGE, answers({
      taskRun: taskRun({ needs: parts.map(task => ({ task, title: 'A part', done: false })) }),
      progress: [taskProgress(1), taskProgress(parts[0]!, { state: 'running' }), taskProgress(parts[1]!)],
    })))
    const word = () => a.container.querySelector('header [data-task-state]')?.textContent
    await until(() => word() === 'Working')
  })

  it('an_arabic_page_says_why_start_is_refused_in_arabic_before_cores_text', async () => {
    const person: Person = { name: null, aylul_calls_me: null, language: 'ar', theme: 'system', updated_at: null }
    const start = { clash: [], allowed: false, code: 'waiting', reason: 'the task waits for T2' }
    const a = (app = await startApp(PAGE, answers({ taskRun: taskRun({ start }), person }), person))
    await until(() => a.text().includes('the task waits for T2'))
    expect(a.text()).toContain('هذه المهمة تنتظر مهمة أخرى قبلها.النص الأصلي: the task waits for T2')
  })

  it('attempts_that_could_not_be_read_do_not_look_like_none', async () => {
    const a = (app = await startApp(PAGE, answers({
      taskRun: taskRun({ latest: attempt({ state: 'failed' }) }),
      attempts: () => Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'storage is unavailable' }, { status: 500 }),
    })))
    await until(() => a.button('Report') !== undefined)
    await click(a.button('Report'))
    await until(() => a.text().includes('The attempts could not be read.'))
    expect(a.text()).not.toContain('No attempts yet')
  })

  it.each([
    ['no attempt', { latest: null }],
    ['an attempt from Start', { latest: attempt({ state: 'committed' }) }],
    ['a running addition', { latest: attempt({ addition: 'Continue.' }) }],
    ['a checks return', { latest: attempt({ state: 'committed', addition: 'Check failed.', origin: 'checks' }) }],
    ['a stopped addition', { latest: attempt({ state: 'stopped', addition: 'Continue.' }) }],
    ['a done task', { done: true }],
    ['Start refused', { start: { clash: [], allowed: false, code: 'task_busy', reason: 'the Planner is judging' } }],
  ] satisfies [string, Partial<TaskRun>][] )('the_cap_message_is_absent_with_%s', async (_name, extra) => {
    const a = (app = await startApp(PAGE, answers({
      taskRun: taskRun({ latest: attempt({ state: 'committed', addition: 'Continue.' }), ...extra }),
    })))
    await until(() => modelInput() !== null)
    expect(a.text()).not.toContain("Stopped after the Planner's third addition; back to you")
  })

  it('mark_done_updates_the_header', async () => {
    const a = (app = await startApp(PAGE, answers({
      markDone: (request: Request) => {
        void request
        return Response.json(taskRun({ done: true, done_at: '2026-11-08T11:00:00Z' }))
      },
    })))
    await until(() => a.button('Mark done') !== undefined)
    await click(a.button('Mark done'))
    await until(() => a.button('Mark not done') !== undefined)
    expect(a.bodies).toContainEqual(expect.objectContaining({ done: true }))
  })

  it('a_retry_after_a_network_error_reuses_the_command_id', async () => {
    let tries = 0
    const a = (app = await startApp(PAGE, answers({
      startAttempt: () => {
        tries += 1
        if (tries === 1) throw new TypeError('network down')
        return Response.json(attempt(), { status: 201 })
      },
    })))
    await until(() => a.button('Start') !== undefined)
    await click(a.button('Start'))
    await until(() => tries === 1 && a.text().includes('not reachable'))
    await click(a.button('Start'))
    await until(() => tries === 2)
    const sent = a.bodies as { command_id: string }[]
    expect(sent).toHaveLength(2)
    expect(sent[1]!.command_id).toBe(sent[0]!.command_id)
  })

  it('the_report_reads_the_attempts_again_until_the_newest_ends', async () => {
    let current = [attempt()]
    const a = (app = await startApp(PAGE, answers({
      taskRun: () => Response.json(taskRun({ latest: current[0]! })),
      attempts: () => Response.json(current),
    })))
    await until(() => a.button('Report') !== undefined)
    await click(a.button('Report'))
    await until(() => a.text().includes('Attempt 1'))
    current = [attempt({ state: 'committed', commit: 'abc123', ended_at: '2026-11-08T10:05:00Z' })]
    const source = a.sources.find(item => item.url.includes('/api/projects/p1/'))!
    await act(async () => source.caughtUp(0))
    await act(async () => source.durable(1, 'TaskProgressChanged', null, { project_id: 'p1', workflow_id: 'w1', version: 1, task: 1, attempt_id: 'a1' }))
    await until(() => a.text().includes('abc123'))
  })

  it('the_report_shows_the_executors_report_as_plain_text', async () => {
    const report = 'Added the login form.\n  The T2 test waits for T2.\n<b>not markup</b>'
    const committed = attempt({ state: 'committed', commit: 'abc123', ended_at: '2026-11-08T10:05:00Z', report })
    const a = (app = await startApp(PAGE, answers({
      taskRun: taskRun({ latest: committed }),
      attempts: [committed],
    })))
    await until(() => a.button('Report') !== undefined)
    await click(a.button('Report'))
    await until(() => a.text().includes('abc123'))
    const shown = document.querySelector<HTMLElement>('[aria-label="Executor report"]')
    expect(shown?.textContent).toBe(report)
    expect(shown?.querySelector('b')).toBeNull()
  })

  it('the_report_shows_the_planners_addition_as_plain_text', async () => {
    const addition = 'Finish the checks.\n  <b>x</b>\nThen report.'
    const first = attempt({ state: 'committed', commit: 'abc123' })
    const second = attempt({ id: 'a2', number: 2, state: 'committed', commit: 'def456', addition })
    const a = (app = await startApp(PAGE, answers({
      taskRun: taskRun({ latest: second }),
      attempts: [second, first],
    })))
    await until(() => a.button('Report') !== undefined)
    await click(a.button('Report'))
    await until(() => a.text().includes('Attempt 2'))
    const cards = document.querySelectorAll('[aria-label="Attempts"] > li')
    expect(cards).toHaveLength(2)
    expect(cards[0]?.textContent).toContain("Carried on with the Planner's addition")
    const shown = cards[0]?.querySelector<HTMLElement>('[aria-label="Planner\'s addition"]')
    expect(shown?.textContent).toBe(addition)
    expect(shown?.dir).toBe('auto')
    expect(shown?.classList.contains('whitespace-pre-wrap')).toBe(true)
    expect(shown?.querySelector('b')).toBeNull()
    expect(cards[1]?.textContent).toContain('Began from Start')
    expect(cards[1]?.querySelector('[aria-label="Planner\'s addition"]')).toBeNull()
  })

  it('the_report_shows_nothing_extra_without_a_report', async () => {
    const committed = attempt({ state: 'committed', commit: 'abc123', ended_at: '2026-11-08T10:05:00Z' })
    const a = (app = await startApp(PAGE, answers({
      taskRun: taskRun({ latest: committed }),
      attempts: [committed],
    })))
    await until(() => a.button('Report') !== undefined)
    await click(a.button('Report'))
    await until(() => a.text().includes('abc123'))
    expect(document.querySelector('[aria-label="Executor report"]')).toBeNull()
  })

  it('a_task_core_cannot_find_shows_its_message_and_reads_once', async () => {
    let reads = 0
    const a = (app = await startApp(PAGE, answers({
      taskRun: () => {
        reads += 1
        return Response.json({ code: 'INVALID_COMMAND', message: 'not found: task or attempt' }, { status: 404 })
      },
    })))
    await until(() => a.text().includes('not found: task or attempt'))
    expect(a.text()).toContain('INVALID_COMMAND')
    expect(a.text()).not.toContain('Reading the task')
    expect(reads).toBe(1)
    // The app's client retries by default; the read itself must not retry Core's answer.
    const retry = taskRunQuery('w1', 1, 1).retry
    expect(typeof retry).toBe('function')
    const shouldRetry = retry as (failures: number, error: Error) => boolean
    // The transport tags each error with its request's method; only a GET is eligible to retry.
    const read = { method: 'GET' }
    expect(shouldRetry(0, new ApiError({ kind: 'daemon', status: 404, code: 'INVALID_COMMAND' }, 'not found', read))).toBe(false)
    expect(shouldRetry(0, new ApiError({ kind: 'unreachable' }, 'The daemon is not reachable', read))).toBe(true)
  })

  it('the_run_keeps_reading_after_the_commit_until_the_turn_ends', async () => {
    let ended = false
    const routes = answers({
      taskRun: taskRun({
        latest: attempt({ state: 'committed', commit: 'abc123', operation_id: 'op1', ended_at: '2026-11-08T10:05:00Z' }),
      }),
    })
    routes['GET /api/threads/t1/operations'] = () =>
      Response.json([{ ...runningOperation(), finished_at: ended ? '2026-11-08T10:06:00Z' : null }])
    routes['GET /api/threads/t1/entries'] = () => Response.json(ended
      ? [userEntry('u1', 'Do task T1.'), agentEntry('a1', 'Committed; the T2 test waits for T2.')]
      : [userEntry('u1', 'Do task T1.')])
    const a = (app = await startApp(PAGE, routes))
    await until(() => a.button('Run') !== undefined)
    await click(a.button('Run'))
    await until(() => a.text().includes('Do task T1.'))
    ended = true
    const thread = a.sources.find(item => item.param('thread_id') === 't1')!
    await act(async () => thread.caughtUp(0))
    await act(async () => thread.durable(1, 'ThreadEntryAppended', 't1', { kind: 'AgentMessage' }))
    await until(() => a.text().includes('the T2 test waits for T2.'))
  })

  const element = (id: string, name: string, extra: Partial<DesignElement> = {}): DesignElement => ({
    id, revision: 2, project_id: 'p1', part_id: 'web', outcomes: [], deleted: false, written_by: 't1', created_at: 'x',
    content: { kind: 'table', name, purpose: `${name} purpose`, columns: id === 'E2'
      ? [{ name: 'user_id', type_name: 'uuid', references: { table: 'E1', column: 'id' } }] : [{ name: 'id', type_name: 'uuid', primary_key: true }] },
    ...extra,
  })
  async function openBrief(elements: DesignElement[] | undefined, mockup?: {
    mockup_id: string; revision: number; screen_id: string; screen_revision: number; regions: string[]
  }) {
    const saved: AttemptBrief = {
      attempt: attempt({ state: 'committed' }), captured_at: '2026-11-08T10:00:01Z', consumers: [], consumers_more: false,
      context: {
        map_revision: 1, parts: [], plan: { plan_id: 'plan1', title: 'Plan', version: 1, workflow_id: 'w1' },
        standards: { base: 1, additions: null },
        task: { acceptance: [], goal: 'g', number: 1, reads: [], title: 'Login', writes: [],
          ...(mockup ? { contract: { mockups: [mockup] } } : {}) },
        unowned_paths: [], ...(elements === undefined ? {} : { elements }),
      } as unknown as AttemptBrief['context'],
    }
    const a = (app = await startApp(PAGE, { ...answers({ attempts: [attempt({ state: 'committed' })] }), 'GET /api/attempts/a1/brief': saved }))
    const tab = () => [...document.querySelectorAll<HTMLElement>('[role="tab"]')].find((t) => t.textContent === 'Report')
    await until(() => tab() !== undefined)
    await act(async () => { tab()?.click() })
    const heading = () => [...document.querySelectorAll<HTMLButtonElement>('button[aria-expanded]')].find((b) => b.textContent.includes('Attempt 1'))
    await until(() => heading() !== undefined)
    await click(heading())
    await until(() => document.querySelector('[aria-label="Attempt brief"]') !== null)
    return a
  }

  it('the_brief_lists_its_pinned_revisions_in_full', async () => {
    await openBrief([element('E1', 'users'), element('E2', 'sessions')])
    const pinned = document.querySelector('[aria-label="Pinned elements"]')!
    expect(pinned.textContent).toContain('Tables and screens')
    expect(pinned.textContent).toContain('E1 r2 · table users')
    expect(pinned.textContent).toContain('E2 r2 · table sessions')
    expect(pinned.querySelector('table[aria-label="sessions columns"]')?.textContent).toContain('→ users.id')
  })

  it('a_brief_without_elements_has_no_pinned_section', async () => {
    await openBrief(undefined)
    expect(document.querySelector('[aria-label="Pinned elements"]')).toBeNull()
    expect(document.querySelector('[aria-label="Attempt brief"]')!.textContent).not.toContain('Tables and screens')
  })

  it('links the recorded mockup revision and region from the attempt brief', async () => {
    await openBrief(undefined, { mockup_id: 'login', revision: 2, screen_id: 'E1', screen_revision: 4, regions: ['login-form'] })
    const pinned = document.querySelector('[aria-label="Approved mockups"]')!
    expect(pinned.textContent).toContain('login-form')
    const href = new URL(pinned.querySelector('a')!.href)
    expect(href.searchParams.get('mockup_id')).toBe('login')
    expect(href.searchParams.get('revision')).toBe('2')
  })
})

describe('the task page delivery links', () => {
  it('shows only this task\'s scopes with owners, and the outcomes it serves', async () => {
    const own = (path: string, part: string | null) => ({
      path, owners: part === null ? [] : [{ part_id: part, via: 'Folder' as const }],
    })
    const plan = planFixture({
      tasks: [
        planTask(1, 'Schema', { writes: ['db/users.sql'], reads: ['docs/spec.md'] }),
        planTask(2, 'Login screen', { writes: ['web/login.tsx'] }),
      ],
      delivery: {
        map_revision: 1, approval_missing: [],
        outcomes: [{ outcome_id: 'o1', title: 'People sign in' }],
        parts: [{ part_id: 'pa', title: 'Database' }, { part_id: 'pb', title: 'Web' }],
        task_parts: [{ part_id: 'pa', title: 'Database' }, { part_id: 'pb', title: 'Web' }],
        tasks: [
          { number: 1, ownership: { writes: [own('db/users.sql', 'pa')], reads: [own('docs/spec.md', null)] } },
          { number: 2, ownership: { writes: [own('web/login.tsx', 'pb')], reads: [] } },
        ],
      },
    })
    const a = (app = await startApp(PAGE, answers({ plan, taskRun: taskRun() })))
    await until(() => a.text().includes('db/users.sql'))
    expect(a.text()).not.toContain('web/login.tsx')
    const hrefs = [...a.container.querySelectorAll('a')].map((l) => [l.textContent, l.getAttribute('href')])
    expect(hrefs).toContainEqual(['Database', '/projects/p1/workspace?view=map&part=pa'])
    expect(hrefs).toContainEqual(['People sign in', '/projects/p1/workspace?view=roadmap&outcome=o1'])
    expect(a.text()).toContain('unmapped')
    // The part stands beside its path, not glued to it, whichever way its own name reads.
    const row = [...a.container.querySelectorAll('li')].find(item => item.textContent?.startsWith('db/users.sql'))
    expect(row?.textContent).toBe('db/users.sql Database')
    expect(row?.querySelector('a')?.className).not.toMatch(/\bm[se]-/)
  })
})
