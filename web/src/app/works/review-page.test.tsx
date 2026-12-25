// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { startApp, type TestApp, until } from '@/test/test-app'
import { attemptOfWork, checkFixture, checksOfWork, passedChecks, workAnswers, workChangesFixture, workFixture } from '@/test/work-fixtures'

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
