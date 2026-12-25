// @vitest-environment happy-dom
//
// What a person decides a task on: what Shadows' checks proved, what the executor did not verify, what
// else came with its work, who called it done and over what, and whether it still holds.

import { act } from 'react'
import { afterEach, describe, expect, it } from 'vitest'
import type { Person } from '@/api/person'
import type { Attempt, TaskRun } from '@/api/runs'
import { attemptFixture, planFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type TestApp, startApp, until } from '@/test/test-app'

const PAGE = '/projects/p1/workflows/w1/versions/1/tasks/1'

let app: TestApp | null = null
afterEach(() => {
  app?.unmount()
  app = null
})

const range = (extra: Partial<NonNullable<Attempt['range']>> = {}): NonNullable<Attempt['range']> =>
  ({ start: 'aaaaaaa1', whole: true, commits: [], more_commits: 0, changed_tests: [], ...extra })

const committed = (extra: Partial<Attempt> = {}) => attemptFixture({
  operation_id: 'op1', state: 'committed', ended_at: '2026-11-08T10:01:00Z', commit: '123abcd89',
  report: 'The orders are kept.', not_verified: [], range: range(), ...extra,
})

const taskRun = (extra: Partial<TaskRun> = {}): TaskRun => ({
  task: 1, author_waiting: false, confirmation: null, done: false, done_at: null, done_by: null, stands_over: null,
  no_longer_holds: false, done_reason: null, latest: null, needs: [], set_aside: null,
  start: { clash: [], allowed: false, code: 'task_busy', reason: 'Waits for judgment' },
  executor: { harness: 'claude-code', model: 'opus', effort: null, chosen_at: 'now', chosen_by: 'person' },
  ...extra,
})

async function open(run: TaskRun, language: 'en' | 'ar' = 'en', extra: Parameters<typeof answers>[0] = {}): Promise<TestApp> {
  const person: Person = { name: null, aylul_calls_me: null, language, theme: 'system', updated_at: null }
  const attempts = run.latest === null ? [] : [run.latest]
  app = await startApp(PAGE, answers({ taskRun: run, attempts, person, ...extra }), person)
  await until(() => app!.container.querySelector('header h1') !== null)
  return app
}

const part = (name: string) => document.querySelector<HTMLElement>(`header [data-${name}]`)
const press = (button: HTMLElement | undefined) => act(async () => { button?.click() })

const doubtful = () => taskRun({
  latest: committed({
    not_verified: ['The mail was not sent', 'The page was not opened'],
    range: range({
      commits: [{ commit: 'bbbbbbb2c', outside: ['docs/orders.md'], more_outside: 2 }], more_commits: 1,
      changed_tests: [{ path: 'src/cart.test.ts', change: 'modified' }, { path: 'src/pay.test.ts', change: 'deleted' }],
    }),
  }),
  confirmation: { state: 'proved_nothing', head: '123abcd89', waiting_for: null, checked_commit: 'same' },
})

describe('before a task is marked done', () => {
  it.each([
    ['en', ['Nothing was proved at the reported commit 123abcd', 'The mail was not sent', 'The page was not opened',
      'Earlier tests this work changed: 1', 'Earlier tests this work deleted: 1', 'Commits no task reported: 2']],
    ['ar', ['لم يثبت شيء عند الإيداع المُبلَّغ عنه 123abcd', 'The mail was not sent', 'The page was not opened',
      'اختبارات سابقة غيّرها هذا العمل: 1', 'اختبارات سابقة حذفها هذا العمل: 1', 'إيداعات لم تُبلِّغ عنها أي مهمة: 2']],
  ] as const)('the header says in %s what was proved, what was not verified and what else came with it', async (language, words) => {
    await open(doubtful(), language)
    await until(() => part('before-done') !== null)
    for (const word of words) expect(part('before-done')!.textContent).toContain(word)
    expect(part('before-done')!.innerHTML).not.toContain('success')
  })

  it('names each of them in the report, one press away', async () => {
    const a = await open(doubtful())
    await until(() => a.button('Read it in the report') !== undefined)
    await press(a.button('Read it in the report'))
    await until(() => document.querySelector('#attempt-a1') !== null)
    const report = document.querySelector('#attempt-a1')!.textContent
    for (const words of ['The mail was not sent', 'src/cart.test.ts · changed', 'src/pay.test.ts · deleted', 'bbbbbbb',
      'docs/orders.md', 'and 2 more', 'and 1 more']) expect(report).toContain(words)
  })

  it('an executor that named nothing and changed nothing else is told so, and nothing is made of it above', async () => {
    const a = await open(taskRun({ latest: committed(),
      confirmation: { state: 'passed', head: '123abcd89', waiting_for: null, checked_commit: 'same' } }))
    await until(() => part('before-done') !== null)
    expect(part('before-done')!.textContent).toContain('Passed at the reported commit 123abcd')
    expect(a.button('Read it in the report')).toBeUndefined()
    await press(a.button('Report'))
    await until(() => a.text().includes('The executor named nothing that it did not verify.'))
    expect(a.text()).toContain('No other commit came with it, and no earlier test was changed.')
  })

  it('names what the agent wrote outside its folder, the first three and how many more', async () => {
    const paths = ['a', 'b', 'c', 'd', 'e'].map(name => `C:/of-the-person/${name}.txt`)
    const wrote = { wrote_outside: paths }
    await open(taskRun({ latest: committed(wrote) }), 'ar', { attempts: [committed({ ...wrote, id: 'a0', state: 'stopped', commit: null })] })
    const named = () => document.querySelector('header ul[aria-label="كتب أيضًا خارج المكان المحدد له:"]')
    await until(() => named() !== null)
    expect([...named()!.querySelectorAll('li')].map(line => line.textContent)).toEqual(paths.slice(0, 3))
    expect(named()!.parentElement!.textContent).toContain('عرض البقية (2)')
    // An attempt that never reported says it too.
    await press(app!.button('التقرير'))
    await until(() => document.querySelector('#attempt-a0')?.textContent.includes(paths[0]) === true)
  })

  it('names in Arabic whom the checks wait for', async () => {
    await open(taskRun({ latest: committed(),
      confirmation: { state: 'waiting', head: null, waiting_for: { kind: 'executor', task: 2 }, checked_commit: null } }), 'ar')
    await until(() => part('before-done')?.textContent.includes('بانتظار انتهاء منفِّذ T2') === true)
  })

  it('what was never asked is not known, not nothing', async () => {
    const a = await open(taskRun({ latest: committed({ not_verified: null, range: null }) }))
    await press(a.button('Report'))
    await until(() => a.text().includes('is not known: this report is older than these questions.'))
    expect(a.text()).not.toContain('The executor named nothing')
    expect(a.text()).not.toContain('No other commit came with it')
  })

  it('work whose start is gone says that only the reported commit was read', async () => {
    const a = await open(taskRun({ latest: committed({ range: range({ whole: false }) }) }))
    await until(() => part('before-done')?.textContent.includes('only the reported commit was read') === true)
    await press(a.button('Report'))
    await until(() => document.querySelector('#attempt-a1') !== null)
    expect(document.querySelector('#attempt-a1')!.textContent).not.toContain('No other commit came with it')
  })
})

describe('a done task', () => {
  it.each([
    ['the Planner, over checks that passed', { done_by: 'planner', stands_over: 'passed' },
      'Marked done by the Planner', 'Its checks had passed.', 'علّمها المخطِّط مكتملة', 'كانت فحوصها قد نجحت.'],
    ['the person, with no commit', { done_by: 'person', stands_over: 'no_commit' },
      'Marked done by you', 'No commit of it was reported.', 'علّمتها أنت مكتملة', 'لم يُبلَّغ عن إيداع لها.'],
    ['nobody known, over nothing known', { done_by: 'unknown', stands_over: 'unknown' },
      'It is not known who marked it done', 'What its checks said then is not known.', 'لا يُعرف من علّمها مكتملة', 'لا يُعرف ما قالته فحوصها حينها.'],
  ] satisfies [string, Partial<TaskRun>, string, string, string, string][])('says it was marked by %s', async (_name, mark, who, over, whoAr, overAr) => {
    for (const [language, words] of [['en', [who, over]], ['ar', [whoAr, overAr]]] as const) {
      await open(taskRun({ done: true, done_at: '2026-11-08T11:00:00Z', latest: committed(), ...mark }), language)
      await until(() => part('done-mark') !== null)
      for (const word of words) expect(part('done-mark')!.textContent).toContain(word)
      app!.unmount()
      app = null
    }
  })

  it('whose check failed later says so and can be kept done', async () => {
    const run = taskRun({ done: true, done_at: '2026-11-08T11:00:00Z', done_by: 'planner', stands_over: 'passed',
      no_longer_holds: true, latest: committed() })
    const a = await open(run, 'en', { markDone: () => Response.json({ ...run, no_longer_holds: false, done_by: 'person' }) })
    await until(() => part('no-longer-holds') !== null)
    expect(part('no-longer-holds')!.textContent).toContain('A check of it did not pass when the project was last rechecked.')
    await press(a.button('Keep it done'))
    await until(() => a.calls.includes('PUT /api/workflows/w1/versions/1/tasks/1/done'))
    expect(a.bodies.at(-1)).toMatchObject({ done: true })
  })

  it('says it in Arabic', async () => {
    const a = await open(taskRun({ done: true, done_at: '2026-11-08T11:00:00Z', done_by: 'planner', stands_over: 'passed',
      no_longer_holds: true, latest: committed() }), 'ar')
    await until(() => part('no-longer-holds')?.textContent.includes('لم ينجح فحص لها في آخر إعادة فحص للمشروع.') === true)
    expect(a.button('أبقها مكتملة')).toBeDefined()
  })
})

describe('a divided task', () => {
  it.each([
    ['proved_nothing', 'Its own checks proved nothing', 'لم تثبت فحوصها شيئًا'],
    ['partly_proved', 'Its own checks proved only part of it', 'أثبتت فحوصها بعضها فقط'],
  ] as const)('whose own checks ended %s says so, and which check tested nothing', async (state, english, arabic) => {
    const run = taskRun({ done: true, done_by: 'shadows', stands_over: state, closing: { state, checks: [
      { id: 'unit', outcome: 'passed', proved_nothing: true, exit_code: 0, output: 'no tests to run', finished_at: 'now' },
    ] } })
    const plan = { ...planFixture({ state: 'Frozen', frozen_at: 'now' }), splits: [{ task: 1, parts: [2] }] }
    for (const [language, words, row] of [['en', english, 'unit · ended well, but ran no test'], ['ar', arabic, 'unit']] as const) {
      const a = await open(run, language, { plan })
      await until(() => a.text().includes(words))
      expect([...a.container.querySelectorAll('summary')].some(line => line.textContent.includes(row))).toBe(true)
      a.unmount()
      app = null
    }
  })
})
