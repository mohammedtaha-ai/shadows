// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { startApp, type TestApp, until } from '@/test/test-app'
import { attemptOfWork, checkFixture, checksOfWork, combinedFixture, passedChecks, runOfWork, workAnswers, workChangesFixture, workFixture } from '@/test/work-fixtures'

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined })

const page = '/projects/p1/works/k1'
const section = (name: string) => document.querySelector(`section[aria-label="${name}"]`)
const arabic = { name: null, aylul_calls_me: null, language: 'ar', theme: 'system', updated_at: null } as const

it('answers whether the work may come in before anything else, with each proven line beside its check', async () => {
  app = await startApp(page, workAnswers())
  await until(() => section('Proven') !== null)
  const words = app.text()
  expect(words).toContain('The checks prove everything that was agreed.')
  expect(section('Look at these first')).toBeNull()
  const proven = section('Proven')!.textContent
  expect(proven).toContain('A wrong price is refused')
  expect(proven).toContain('npm test c2')
  expect(proven).toContain('bbbbbbb')
  // Its files are named from the project's folder.
  await until(() => section('Files')?.querySelectorAll('li').length === 2)
  expect(section('Files')!.textContent).toContain('orders.ts')
  expect(section('Files')!.textContent).not.toContain('shop/orders.ts')
  expect(section('Files')!.textContent).toContain('Codex and you')
  // The verdict stands before the proof, and the proof before the files.
  const order = app.text()
  expect(order.indexOf('The checks prove everything')).toBeLessThan(order.indexOf('A wrong price is refused'))
  expect(order.indexOf('A wrong price is refused')).toBeLessThan(order.indexOf('orders.ts'))
})

it('says why the files wait although the person chose their rules', async () => {
  const inForce = { mode: 'isolated', from: 'project', stricter_because: { kind: 'policy', rule: { rule: 'no_policy' } }, grant: null }
  app = await startApp(page, { ...workAnswers({ attempt: { mode_from: 'project' } }), 'GET /api/projects/p1/work-modes': {
    set: 'autonomous', in_force: inForce, roles: [{ role: 'executor', set: null, in_force: inForce }], policy: { kind: 'none' }, copies: [], direct: [],
  } })
  await until(() => app!.text().includes('no rules are written yet'))
  expect(app.text()).not.toContain('From this project’s setting')
})

it('puts a check that tested nothing first and never among what is proven', async () => {
  app = await startApp(page, workAnswers({
    checks: checksOfWork('partly_proved', checkFixture('c1'), checkFixture('c2', { proved_nothing: true })),
  }))
  await until(() => section('Look at these first') !== null)
  expect(section('Look at these first')!.textContent).toContain('A wrong price is refused')
  expect(section('Proven')!.textContent).not.toContain('A wrong price is refused')
  expect(app.text()).toContain('Part of what was agreed is not proven.')
})

it('says a proven result also changed what nobody agreed on, and names it', async () => {
  app = await startApp(page, {
    ...workAnswers({ attempt: { range: { changed_tests: [{ path: 'orders.test.ts', change: 'modified' }] }, not_verified: ['The speed on a full table'] } }),
    'GET /api/attempts/a1/changes': {
      declared: ['orders.ts'], writes: 2, source: 'commit', more: 0,
      files: [{ path: 'orders.ts', change: 'modified', declared: true }, { path: 'settings.json', change: 'modified', declared: false }],
    },
  })
  await until(() => section('Look at these first') !== null)
  expect(app.text()).toContain('it also changes things nobody agreed on')
  expect(section('Look at these first')!.textContent).toContain('settings.json')
  expect(section('Look at these first')!.textContent).toContain('orders.test.ts')
  expect(section('What the agent says it did not check')!.textContent).toContain('The speed on a full table')
})

it('warns of no check while the agent still works, and shows the files so far', async () => {
  app = await startApp(page, workAnswers({
    work: workFixture({ state: 'open', result: null, result_tree: null }), checks: checksOfWork('none'),
    attempt: attemptOfWork({ state: 'running', commit: null, range: null }),
  }))
  await until(() => section('Files')?.querySelectorAll('li').length === 2 && app!.urls.includes('GET /api/attempts/a1/checks'))
  await act(async () => { await new Promise(done => setTimeout(done, 100)) })
  expect(app.text()).toContain('Work is still going on.')
  expect(section('Look at these first')).toBeNull()
})

it('stops calling lines proven once files were edited after the last saved step', async () => {
  app = await startApp(page, workAnswers({ changes: workChangesFixture({ uncommitted: ['shop/orders.ts'] }) }))
  await until(() => section('Look at these first') !== null)
  expect(section('Proven')).toBeNull()
  expect(section('Look at these first')!.textContent).toContain('it needs a new check')
})

it.each([['a task', {}], ['a conversation', { owner: { kind: 'thread', thread_id: 't1' } as const }]])(
  'names what the agent of %s wrote after its result, which accepting would leave behind', async (_, over) => {
    app = await startApp(page, workAnswers({ work: workFixture(over), changes: workChangesFixture({ left_out: ['shop/late.ts'] }) }))
    await until(() => section('Look at these first') !== null)
    expect(section('Look at these first')!.textContent).toContain('late.ts')
    expect(section('Look at these first')!.textContent).toContain('not in the result')
  })

it('starts from the files when the work came from a conversation, and calls nothing proven', async () => {
  app = await startApp(page, workAnswers({ work: workFixture({ owner: { kind: 'thread', thread_id: 't1' } }) }))
  await until(() => section('Files') !== null)
  expect(app.text()).toContain('Nothing was agreed that a check can prove. Judge it by its files.')
  expect(section('Proven')).toBeNull()
})

it('believes the newest run: a check that failed together with the person’s files is not proven by its first run', async () => {
  app = await startApp(page, {
    ...workAnswers({ work: workFixture({ reason: { kind: 'checks_not_passed', checks: ['c2'], not_run: [], proved_nothing: [] } }) }),
    'GET /api/works/k1/combined-checks': combinedFixture(),
  })
  await until(() => section('Look at these first') !== null)
  expect(section('Look at these first')!.textContent).toContain('A wrong price is refused')
  expect(section('Look at these first')!.textContent).toContain('expected 5, got 0')
  expect(section('Proven')!.textContent).not.toContain('A wrong price is refused')
  expect(app.text()).not.toContain('The checks prove everything that was agreed.')
})

it('never reads as plainly proven once its agent wrote outside its folder, and says what holds it', async () => {
  const paths = ['C:/of-the-person/notes.txt']
  const attempt = { wrote_outside: paths }
  app = await startApp(page, workAnswers({ attempt }))
  await until(() => section('Look at these first') !== null)
  expect(section('Look at these first')!.textContent).toContain('C:/of-the-person/notes.txt')
  expect(app.text()).not.toContain('The checks prove everything that was agreed.')
  app.unmount()
  const rule = { rule: 'wrote_outside', paths } as const
  app = await startApp(page, workAnswers({ attempt, work: workFixture({ reason: { kind: 'policy', rule } }) }))
  await until(() => document.querySelector('[data-held="policy"]') !== null)
  const held = document.querySelector('[data-held="policy"]')!.textContent
  expect(held).toContain('its agent also wrote outside its folder.')
  expect(held).toContain('C:/of-the-person/notes.txt')
})

it('names the edits of the person its agent never saw beside the result it made without them', async () => {
  app = await startApp(page, workAnswers({ attempt: { unseen: ['orders.ts'] } }))
  await until(() => section('Look at these first') !== null)
  expect(section('Look at these first')!.textContent).toContain('so its agent did not see them')
})

it.each([
  ['in the files', { state: 'applied', applied_commit: 'cccccccccccc' }], ['taken back out', { state: 'undone' }],
] as const)('never reads as proven once it was let in over its checks: %s', async (_, over) => {
  app = await startApp(page, {
    ...workAnswers({ work: workFixture({ ...over, accepted_over: { checks: ['c2'], reason: 'The shop opens tonight', at: '2026-12-24T12:05:00Z' } }) }),
    'GET /api/works/k1/combined-checks': null,
  })
  await until(() => section('Look at these first') !== null)
  expect(app.text()).toContain('The shop opens tonight')
  expect(section('Proven')).toBeNull()
  expect(document.querySelector('h1')!.parentElement!.innerHTML).not.toContain('success')
})

it('says of each line what the run it was let in over came to, and proves none of them', async () => {
  app = await startApp(page, {
    ...workAnswers({ work: workFixture({ state: 'applied', applied_commit: 'cccccccccccc', accepted_over: { checks: ['c2'], reason: 'The shop opens tonight', at: '2026-12-24T12:05:00Z' } }) }),
    'GET /api/works/k1/combined-checks': combinedFixture(),
  })
  await until(() => section('Look at these first') !== null)
  const lines = [...section('Look at these first')!.querySelectorAll('li')].map(line => line.textContent)
  expect(lines.find(line => line.includes('A wrong price is refused'))).toContain('Its check did not pass')
  expect(lines.find(line => line.includes('The order is saved'))).toContain('Its check passed, and others of this work did not')
  expect(section('Proven')).toBeNull()
})

it('still says after a reload that its checks are running, and offers no second accept', async () => {
  app = await startApp(page, workAnswers({ work: workFixture({ reason: { kind: 'checking' } }) }))
  await until(() => app!.text().includes('It comes in by itself if they pass'))
  expect(app.button('Accept')).toBeUndefined()
})

it.each([
  ['passed', undefined], ['not_passed', 'A check of it had not passed.'], ['proved_nothing', 'Its checks proved nothing.'], ['no_checks', 'It has no checks.'],
])('says of a done mark only what its checks had said: %s', async (over, words) => {
  app = await startApp(page, { ...workAnswers(),
    'GET /api/workflows/w1/versions/1/tasks/1': runOfWork({ done: true, done_by: 'person', done_at: '2026-12-24T12:00:00Z', stands_over: over }) })
  const mark = () => document.querySelector('[data-done-mark]')?.textContent ?? ''
  await until(() => mark() !== '')
  expect(mark()).toContain('Marked done by you')
  if (words !== undefined) expect(mark()).toContain(words)
  else expect(mark()).not.toContain('check')
})

it('draws a rule and a reason it does not know as plain rows', async () => {
  app = await startApp(page, workAnswers({ work: workFixture({ reason: { kind: 'policy', rule: { rule: 'full_moon' } } as never }) }))
  await until(() => app!.text().includes('full_moon'))
  app.unmount()
  app = await startApp(page, workAnswers({ work: workFixture({ reason: { kind: 'another' } as never }) }))
  await until(() => app!.text().includes('another'))
})

it('counts nothing as proven while the checks cannot be read, and reads them again when asked', async () => {
  let down = true
  app = await startApp(page, {
    ...workAnswers(),
    'GET /api/attempts/a1/checks': () => down ? Response.json({ code: 'INTERNAL', message: 'the store is busy' }, { status: 500 })
      : Response.json(passedChecks()),
  })
  await until(() => app!.text().includes('nothing here counts as proven'))
  expect(section('Proven')).toBeNull()
  down = false
  act(() => app!.button('Retry')!.click())
  await until(() => section('Proven') !== null)
})

it('shows what changed in one file after one press', async () => {
  app = await startApp(page, { ...workAnswers(), 'GET /api/works/k1/difference': { state: 'unchanged', hunks: [], more: 0 } })
  await until(() => section('Files')?.querySelector('button[aria-expanded]') != null)
  expect(app.calls).not.toContain('GET /api/works/k1/difference')
  act(() => section('Files')!.querySelector<HTMLButtonElement>('button[aria-expanded]')!.click())
  await until(() => app!.calls.includes('GET /api/works/k1/difference'))
  expect(decodeURIComponent(app.urls.find(url => url.includes('/difference'))!)).toContain('path=shop/orders.ts')
})

it('reads in Arabic from the verdict to the decision, with paths left to right', async () => {
  app = await startApp(page, { ...workAnswers({ attempt: attemptOfWork({ not_verified: null }) }), 'GET /api/me': arabic }, arabic)
  await until(() => section('ما ثبت') !== null)
  expect(app.text()).toContain('أثبتت الفحوص كل ما اتُّفق عليه.')
  expect(app.text()).toContain('ملفات منفصلة')
  expect(app.text()).not.toMatch(/Proven|Accept|Separate files|Files/)
  expect(app.button('قبول')).toBeDefined()
  const path = [...document.querySelectorAll('bdi')].find(node => node.textContent === 'orders.ts')
  expect(path?.getAttribute('dir')).toBe('ltr')
})
