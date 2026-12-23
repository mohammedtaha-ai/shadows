// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { Attempt, AttemptBrief } from '@/api/runs'
import { answers } from '@/test/fake-daemon'
import { type TestApp, startApp, until } from '@/test/test-app'

const PAGE = '/projects/p1/workflows/w1/versions/1/tasks/1'
let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null })

const attempt = (id: string, number: number, extra: Partial<Attempt> = {}): Attempt => ({
  id, saved: null, project_id: 'p1', workflow_id: 'w1', version: 1, task: 1, number, thread_id: 't1', operation_id: null,
  harness: 'claude-code', model: 'fake-large', effort: null,
  state: 'committed', started_at: '2026-11-08T10:00:00Z', ended_at: null, commit: null,
  reason: null, report: null, addition: null, origin: extra.addition == null ? 'start' : 'planner', ...extra,
})

const brief = (a: Attempt, extra: Partial<AttemptBrief> = {}): AttemptBrief => ({
  attempt: a,
  captured_at: '2026-11-08T10:00:01Z',
  consumers: [{ task: 3, title: 'Mail sender', output: 'send', use_index: 0, purpose: 'Calls send' }],
  consumers_more: true,
  context: {
    map_revision: 4,
    parts: [{
      part: { id: 'api', parent: null, title: 'API', kind: 'backend', folder: 'src', grouping: false, layers: [], rules: [{ id: 'r1', text: 'No SQL' }] },
      paths: [{ path: 'src/api.rs', via: 'Folder' }, { path: 'src/db.rs', via: { Layer: 'store' } }],
    }],
    plan: { plan_id: 'plan1', title: 'Original plan', version: 1, workflow_id: 'w1' },
    standards: { base: 7, additions: 2 },
    task: {
      acceptance: [], goal: 'Original goal', number: 1, reads: [], title: 'Login', writes: ['src/api.rs'],
      contract: {
        symbols: [{ id: 's1', path: 'src/api.rs', kind: 'method', name: 'Count', behavior: [] }],
        produces: [{ id: 'o1', symbol_id: 's1', artifact: null, acceptance: [1, 2] }],
        uses: [
          { source: { kind: 'existing', path: 'src/store.rs', symbol: 'Store' }, purpose: 'Reads the list' },
          { source: { kind: 'task', output: 'send', target: { kind: 'local', task: 2 } }, purpose: 'Sends mail' },
        ],
      },
    },
    contracts: [
      { reference: { kind: 'existing', path: 'src/store.rs', symbol: 'Store' }, producer_title: null, symbol: null },
      {
        reference: { kind: 'task', output: 'send', target: { kind: 'local', task: 2 } }, producer_title: 'Mail sender',
        symbol: { id: 's1', path: 'src/mail.rs', kind: 'function', name: 'send', behavior: [] }, artifact: null,
      },
      { reference: { kind: 'task', output: 'doc', target: { kind: 'local', task: 4 } }, producer_title: null, artifact: 'docs/api.md' },
    ],
    unowned_paths: ['docs/x.md'],
  } as unknown as AttemptBrief['context'],
  ...extra,
})

const click = (element: HTMLElement | null | undefined) => act(async () => { element?.click() })
const heading = (n: number) => [...document.querySelectorAll<HTMLButtonElement>('button[aria-expanded]')]
  .find((b) => b.textContent.includes(`Attempt ${n}`))

const reportTab = async () => {
  await until(() => [...document.querySelectorAll<HTMLElement>('[role="tab"]')].find((t) => t.textContent === 'Report') !== undefined)
  await act(async () => { [...document.querySelectorAll<HTMLElement>('[role="tab"]')].find((t) => t.textContent === 'Report')?.click() })
}

it('the_brief_shows_check_commands_and_acceptance_items', async () => {
  const a = attempt('a1', 1)
  const saved = brief(a)
  saved.context.task.contract!.checks = [{ id: 'count', run: ['go', 'test', './internal/service/...'],
    folder: 'notes', timeout_secs: 30, proves: [1, 2] }]
  app = await startApp(PAGE, { ...answers({ attempts: [a] }), 'GET /api/attempts/a1/brief': saved })
  await reportTab()
  await until(() => heading(1) !== undefined)
  await click(heading(1))
  await until(() => document.querySelector('[aria-label="Attempt brief"]') !== null)
  const text = document.querySelector('[aria-label="Attempt brief"]')!.textContent
  const design = document.querySelector('section[aria-label="Attempt brief"] a[href*="role=ui_ux"]')?.getAttribute('href')
  expect(design).toContain('workflow_id=w1')
  expect(design).toContain('version=1')
  expect(design).toContain('task=1')
  expect(text).toContain('Checks')
  expect(text).toContain('count')
  expect(text).toContain('go test ./internal/service/...')
  expect(text).toContain('Folder: notes')
  expect(text).toContain('Timeout: 30s')
  expect(text).toContain('Acceptance: 1, 2')
})

const decision = (version: number, state: string) => ({ id: 'D1', version, project_id: 'p1', title: 'Use SQLite',
  decision: 'Store everything in SQLite.', rationale: 'r', source: 'planner', state, approved_by: null, created_at: 'x' })

it('the_brief_lists_its_pinned_decisions', async () => {
  const a = attempt('a1', 1)
  const saved = brief(a)
  ;(saved.context as unknown as { decisions: unknown[] }).decisions = [decision(2, 'accepted')]
  app = await startApp(PAGE, { ...answers({ attempts: [a] }), 'GET /api/attempts/a1/brief': saved })
  await reportTab()
  await until(() => heading(1) !== undefined)
  await click(heading(1))
  await until(() => document.querySelector('[aria-label="Attempt brief"]') !== null)
  const text = document.querySelector('[aria-label="Attempt brief"]')!.textContent
  expect(text).toContain('Decisions')
  expect(text).toContain('D1 v2 · Use SQLite')
  expect(text).toContain('Store everything in SQLite.')
  expect(text).not.toContain('superseded since')
})

it('a_superseded_pin_is_labelled', async () => {
  const a = attempt('a1', 1)
  const saved = brief(a)
  ;(saved.context as unknown as { decisions: unknown[] }).decisions = [decision(1, 'superseded')]
  app = await startApp(PAGE, { ...answers({ attempts: [a] }), 'GET /api/attempts/a1/brief': saved })
  await reportTab()
  await until(() => heading(1) !== undefined)
  await click(heading(1))
  await until(() => document.querySelector('[aria-label="Attempt brief"]') !== null)
  expect(document.querySelector('[aria-label="Attempt brief"]')!.textContent).toContain('D1 v1 · Use SQLite (superseded since)')
})

it('brief_view_keeps_original_version', async () => {
  const a1 = attempt('a1', 1, { addition: 'Try again carefully' })
  app = await startApp(PAGE, {
    ...answers({ attempts: [a1] }),
    'GET /api/attempts/a1/brief': brief(a1),
  })
  await reportTab()
  await until(() => heading(1) !== undefined)
  await click(heading(1))
  await until(() => document.querySelector('[aria-label="Attempt brief"]') !== null)
  const text = document.querySelector('[aria-label="Attempt brief"]')!.textContent
  expect(text).toContain('Original plan')
  expect(text).toContain('version 1')
  expect(text).toContain('Original goal')
  expect(text).toContain('map revision 4')
  expect(text).toContain('standards 7')
  expect(text).toContain('fake-large')
  expect(text).toContain('Try again carefully')
  expect(text).toContain('Mail sender')
  expect(text).toContain('Planned consumers of the original version')
  expect(text).toContain('more')
  expect(text).not.toContain('every consumer')
})

it('brief_contract_items_read_as_text', async () => {
  const a1 = attempt('a1', 1)
  app = await startApp(PAGE, {
    ...answers({ attempts: [a1] }),
    'GET /api/attempts/a1/brief': brief(a1),
  })
  await reportTab()
  await until(() => heading(1) !== undefined)
  await click(heading(1))
  await until(() => document.querySelector('[aria-label="Attempt brief"]') !== null)
  const items = [...document.querySelectorAll('[aria-label="Attempt brief"] li')].map((li) => li.textContent)
  expect(items).toContain('o1: method Count in src/api.rs (acceptance 1, 2)')
  expect(items).toContain('existing src/store.rs Store: Reads the list')
  expect(items).toContain('output send of T2: Sends mail')
  expect(items).toContain('existing src/store.rs Store')
  expect(items).toContain('output send of Mail sender: function send in src/mail.rs')
  expect(items).toContain('output doc of T4: artifact docs/api.md')
  expect(items).toContain('src/api.rs (folder)')
  expect(items).toContain('src/db.rs (layer store)')
  expect(items).toContain('r1 No SQL')
  expect(items.some((t) => /[{}"]/.test(t))).toBe(false)
})

it('historical_context_is_labelled', async () => {
  const a1 = attempt('a1', 1)
  app = await startApp(PAGE, {
    ...answers({ attempts: [a1] }),
    'GET /api/attempts/a1/brief': () => Response.json({ code: 'context_not_recorded', reason: 'old' }, { status: 409 }),
  })
  await reportTab()
  await until(() => heading(1) !== undefined)
  await click(heading(1))
  await until(() => document.body.textContent.includes('began before its context was saved'))
  expect(document.querySelector('[aria-label="Attempt brief"]')).toBeNull()
})

it('report_opens_the_selected_attempt_brief', async () => {
  const a2 = attempt('a2', 2)
  const a1 = attempt('a1', 1)
  app = await startApp(PAGE, {
    ...answers({ attempts: [a2, a1] }),
    'GET /api/attempts/a1/brief': brief(a1, { consumers: [], consumers_more: false }),
    'GET /api/attempts/a2/brief': brief(a2, { consumers: [], consumers_more: false }),
  })
  await reportTab()
  await until(() => heading(1) !== undefined)
  expect(app.button('Show details for attempt 1')).toBeDefined()
  const detailsId = heading(1)?.getAttribute('aria-controls')
  expect(detailsId).toBeTruthy()
  expect(document.getElementById(detailsId!)?.hidden).toBe(true)
  await click(heading(1))
  await until(() => app!.calls.includes('GET /api/attempts/a1/brief'))
  expect(app.button('Hide details for attempt 1')).toBeDefined()
  expect(heading(1)?.getAttribute('aria-expanded')).toBe('true')
  expect(document.getElementById(detailsId!)?.hidden).toBe(false)
  expect(app.calls).not.toContain('GET /api/attempts/a2/brief')
  await click(heading(1))
  expect(app.button('Show details for attempt 1')).toBeDefined()
  expect(document.getElementById(detailsId!)?.hidden).toBe(true)
})

it('the_attempt_hash_opens_report_and_that_attempt', async () => {
  const a2 = attempt('a2', 2)
  const a1 = attempt('a1', 1)
  app = await startApp(`${PAGE}#attempt-a1`, {
    ...answers({ attempts: [a2, a1] }),
    'GET /api/attempts/a1/brief': brief(a1, { consumers: [], consumers_more: false }),
  })
  await until(() => document.querySelector('[aria-label="Attempt brief"]') !== null)
  expect(heading(1)?.getAttribute('aria-expanded')).toBe('true')
  expect(heading(2)?.getAttribute('aria-expanded')).toBe('false')
})
