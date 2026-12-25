// @vitest-environment happy-dom
//
// An executor's notice: an item of the Planner's activity, not the person's bubble.

import { createMemoryHistory, createRootRoute, createRoute, createRouter, RouterProvider } from '@tanstack/react-router'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, it } from 'vitest'
import type { AttemptNotice } from '@/api/runs'
import type { ThreadEntry } from '@/api/threads'
import { entryOfKind } from '@/test/contract-fixtures'
import { until } from '@/test/test-app'
import { Entry } from './entry'
import { NoticeItem, noticeTitle } from './notice-item'

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

afterEach(() => { document.body.innerHTML = '' })

const policy = { initial_mode: null, unattended_mode: null } as never

const card = (extra: Partial<AttemptNotice> = {}): AttemptNotice => ({
  workflow_id: 'w1', version: 1, task: 2, title: 'Login screen', attempt: 3, attempt_id: 'a3',
  model: 'sonnet', outcome: 'committed', commit: 'abcdef123456', report: 'It is **done**\n\n- one\n- two',
  reason: null, last_addition: false, ...extra,
})

const notice = (body: string, cardValue: AttemptNotice | null, author = 'Executor'): ThreadEntry => ({
  ...entryOfKind('n1', 'UserMessage', body),
  author: { kind: author, id: author === 'Executor' ? 'thread-x' : 'local' },
  card: cardValue as unknown as ThreadEntry['card'],
})

async function draw(entry: ThreadEntry): Promise<HTMLElement> {
  const host = document.createElement('div')
  document.body.append(host)
  await act(async () => createRoot(host).render(
    <Entry entry={entry} policy={policy} requestedMode={null} projectId="p"
      onPointAt={() => {}} onOpenSubagent={() => {}} />,
  ))
  return host
}

const header = (host: HTMLElement) => host.querySelector('button[aria-expanded]') as HTMLButtonElement

it('an_agent_reply_shows_the_question_and_answer_as_plain_text', async () => {
  const reply = { workflow_id: 'w1', version: 1, task: 2, title: 'Login', attempt_id: 'a3',
    message: '<b>Why?</b>', reply: '<script>answer</script>', reason: null }
  const host = await draw(notice('raw prompt', reply as unknown as AttemptNotice))
  expect(host.textContent).toContain('Reply from task agent · T2')
  expect(host.textContent).toContain('<b>Why?</b>')
  expect(host.textContent).toContain('<script>answer</script>')
  expect(host.querySelector('script, b')).toBeNull()
  expect(host.textContent).not.toContain('raw prompt')
  act(() => header(host).click())
  expect(host.textContent).not.toContain('<script>answer</script>')
})

it('a_failed_agent_reply_shows_the_saved_reason', async () => {
  const reply = { workflow_id: 'w1', version: 1, task: 2, title: 'Login', attempt_id: 'a3',
    message: 'Why?', reply: null, reason: 'The reply turn was interrupted' }
  const host = await draw(notice('raw prompt', reply as unknown as AttemptNotice))
  expect(host.textContent).toContain('No reply from task agent · T2')
  expect(host.textContent).toContain('The reply turn was interrupted')
  expect(noticeTitle(reply)).toBe('No reply from task agent · T2')
})

it('a_notice_draws_as_an_activity_item_not_a_bubble', async () => {
  await import('./reply-text')
  const host = await draw(notice('Shadows instructions to the Planner', card()))
  expect(header(host).textContent).toContain('Executor (sonnet) · T2 · attempt 3 committed')
  expect(host.textContent).toContain('Login screen')
  expect(host.textContent).toContain('abcdef1')
  // Streamdown draws bold as a styled element carrying data-streamdown="strong".
  const bold = () => host.querySelector('strong, [data-streamdown="strong"]')
  await until(() => bold() !== null)
  expect(bold()?.textContent).toBe('done')
  expect(host.textContent).not.toContain('Shadows instructions to the Planner')
  expect(document.querySelector('.surface-glow')).toBeNull()
})

it('under_the_report_a_notice_says_what_was_not_verified_and_which_earlier_test_went', async () => {
  const range = { start: 'aaa', whole: true, commits: [], more_commits: 0, changed_tests: [{ path: 'src/pay.test.ts', change: 'deleted' as const }] }
  const host = await draw(notice('x', card({ not_verified: ['The mail was not sent'], range })))
  expect(host.textContent).toContain('Not verified by the executor')
  expect(host.textContent).toContain('The mail was not sent')
  expect(host.textContent).toContain('src/pay.test.ts · deleted')
  // Nothing to weigh, or a notice from before Core asked: the report stands alone.
  for (const quiet of [{ not_verified: [], range: { ...range, changed_tests: [] } }, {}]) {
    const plain = await draw(notice('x', card(quiet)))
    expect(plain.textContent).not.toMatch(/verif|commit came with it|not known/)
  }
})

it('a_failed_notice_shows_its_reason_and_report', async () => {
  const host = await draw(notice('x', card({ outcome: 'failed', attempt: 1, reason: 'Tests failed', report: 'Tried twice' })))
  expect(header(host).textContent).toContain('attempt 1 failed')
  expect(host.textContent).toContain('Tests failed')
  expect(host.textContent).toContain('Tried twice')
})

it('a_long_report_is_cut_with_show_more', async () => {
  const report = Array.from({ length: 40 }, (_, i) => `line ${i}`).join('\n')
  const host = await draw(notice('x', card({ report })))
  const more = [...host.querySelectorAll('button')].find((b) => b.textContent === 'Show more')
  expect(more).toBeDefined()
  expect(host.querySelector('.max-h-80')).not.toBeNull()
  act(() => more?.click())
  expect([...host.querySelectorAll('button')].some((b) => b.textContent === 'Show less')).toBe(true)
  expect(host.querySelector('.max-h-80')).toBeNull()
})

it('a_notice_without_a_readable_card_shows_its_body_under_executor', async () => {
  const host = await draw(notice('The whole notice text', null))
  expect(header(host).textContent).toBe('Executor')
  expect(host.textContent).toContain('The whole notice text')
})

it('the_header_closes_and_reopens_the_report', async () => {
  const host = await draw(notice('x', card({ report: 'The report text' })))
  expect(host.textContent).toContain('The report text')
  act(() => header(host).click())
  expect(header(host).getAttribute('aria-expanded')).toBe('false')
  expect(host.textContent).not.toContain('The report text')
  act(() => header(host).click())
  expect(host.textContent).toContain('The report text')
})

it('an_old_notice_from_the_person_stays_a_bubble', async () => {
  const host = await draw(notice('[Shadows] Task 2 is done', null, 'User'))
  expect(host.querySelector('.surface-glow')).not.toBeNull()
  expect(host.textContent).toContain('[Shadows] Task 2 is done')
  expect(host.querySelector('button[aria-expanded]')).toBeNull()
})

it('a_shadows_notice_names_shadows', async () => {
  const entry = { ...notice('You changed files without a reason', null, 'Shadows') }
  const host = await draw(entry)
  expect(header(host).textContent).toBe('Shadows')
  expect(host.textContent).toContain('You changed files without a reason')
})

it('a_project_change_shows_its_reason', async () => {
  const change = (reason: string | null, noted: boolean) => ({
    ...entryOfKind('c1', 'ProjectChange', 'x'),
    card: { paths: ['src/a.ts', 'src/b.ts'], reason, noted },
  })
  const noted = await draw(change('Renamed the helper', true))
  expect(noted.textContent).toContain('src/a.ts')
  expect(noted.textContent).toContain('src/b.ts')
  expect(noted.textContent).toContain('Renamed the helper')
  const unnoted = await draw(change(null, false))
  expect(unnoted.textContent).toContain('no reason given')
})

it('a_change_by_nobody_known_is_not_the_agents', async () => {
  const host = await draw({
    ...entryOfKind('c1', 'ProjectChange', 'x'),
    card: { paths: ['src/a.ts'], more: 4, reason: null, noted: false, by: 'unknown', asked: false },
  })
  expect(host.textContent).toContain('Not known who changed them')
  expect(host.textContent).not.toContain('no reason given')
  expect(host.textContent).toContain('and 4 more')
})

it('ordinary_notices_still_render', async () => {
  const host = await draw(notice('x', card()))
  expect(host.querySelector('[aria-label="Contract conflict notice"]')).toBeNull()
  expect(header(host).textContent).toContain('attempt 3 committed')
})

it('a_notice_with_a_conflict_adds_the_conflict_card', async () => {
  const conflict = {
    attempt_id: 'a3', project_id: 'p', workflow_id: 'w1', version: 1, task: 2, expected: 'E1', observed: 'O1',
    evidence: [], attempt_state: 'stopped', scope_held: false, delivery: 'delivered', created_at: 'now',
  } as AttemptNotice['conflict']
  const root = createRootRoute({ component: () => <NoticeItem body="x" card={card({ conflict, report: null })} /> })
  const task = createRoute({ getParentRoute: () => root, path: '/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task' })
  const router = createRouter({ routeTree: root.addChildren([task]), history: createMemoryHistory({ initialEntries: ['/'] }) })
  const host = document.createElement('div')
  document.body.append(host)
  await act(async () => createRoot(host).render(<RouterProvider router={router} />))
  expect(header(host).textContent).toContain('Executor (sonnet)')
  expect(host.textContent).toContain('E1')
  expect(host.textContent).toContain('O1')
})

it('a_streamed_conflict_notice_reaches_the_conversation', async () => {
  const { startApp } = await import('@/test/test-app')
  const { answers } = await import('@/test/fake-daemon')
  const conflict = {
    attempt_id: 'a3', project_id: 'p1', workflow_id: 'w1', version: 1, task: 2, expected: 'E1', observed: 'O1',
    evidence: [], attempt_state: 'stopped', scope_held: false, delivery: 'delivered', created_at: 'now',
  }
  const app = await startApp('/projects/p1/threads/t1', answers({
    entries: [notice('x', card({ conflict } as Partial<AttemptNotice>))],
  }))
  try {
    await until(() => app.sources.length > 0)
    await act(async () => { app.sources.filter((x) => x.url.includes('/threads/t1/')).forEach((x) => x.caughtUp(0)) })
    // In view without opening the turn's activity.
    await until(() => app.text().includes('E1'))
    expect(app.text()).toContain('O1')
    expect(app.text()).toContain('Executor (sonnet)')
  } finally { app.unmount() }
})

it('an_interrupted_notice_lists_the_files_it_left', async () => {
  const host = await draw(notice('Planner text', card({ outcome: 'interrupted', commit: null, report: null,
    left_files: ['src/a.rs', 'src/b.rs'] })))
  expect(header(host).textContent).toContain('attempt 3 interrupted')
  expect(host.textContent).toContain('Uncommitted files')
  expect(host.textContent).toContain('src/a.rs')
  expect(host.textContent).toContain('src/b.rs')
  expect(host.textContent).toContain('A new Start continues from these files.')
  expect(host.textContent).not.toContain('Planner text')
  expect(noticeTitle(card({ outcome: 'interrupted' }))).toContain('attempt 3 interrupted')
})

it('a_stopped_notice_with_no_files_says_so', async () => {
  const host = await draw(notice('Planner text', card({ outcome: 'stopped', commit: null, report: null, left_files: [] })))
  expect(header(host).textContent).toContain('attempt 3 stopped by you')
  expect(host.textContent).toContain('No uncommitted files')
  expect(host.textContent).toContain('A new Start continues from these files.')
})

it('unknown_left_files_say_unknown', async () => {
  const host = await draw(notice('Planner text', card({ outcome: 'interrupted', commit: null, report: null, left_files: null })))
  expect(host.textContent).toContain('Uncommitted files: unknown')
})

it('shows saved files separately from those left in the folder', async () => {
  const host = await draw(notice('Planner text', card({ outcome: 'stopped', commit: null, report: null,
    saved_files: ['web/a'], left_files: ['web/b'] })))
  expect(host.textContent).toContain('Saved files')
  expect(host.textContent).toContain('web/a')
  expect(host.textContent).toContain('web/b')
})
