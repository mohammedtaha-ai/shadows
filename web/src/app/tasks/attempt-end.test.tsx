// @vitest-environment happy-dom
//
// A task whose last try did not finish: the page says why in the words the conversation uses, what to
// do next and what is kept, and it promises nobody a result that does not exist.

import { act } from 'react'
import { afterEach, describe, expect, it } from 'vitest'
import type { Person } from '@/api/person'
import type { Attempt, TaskRun } from '@/api/runs'
import type { Operation } from '@/api/threads'
import { attemptFixture, completedOperation, planFixture, planTask } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type TestApp, startApp, until } from '@/test/test-app'

const PAGE = '/projects/p1/workflows/w1/versions/1/tasks/1'
const SIGNED_OUT = 'Authentication required: API Error: 401 Please run /login'

let app: TestApp | null = null
afterEach(() => {
  app?.unmount()
  app = null
})

const attempt = (extra: Partial<Attempt> = {}) =>
  attemptFixture({ operation_id: 'op1', state: 'failed', ended_at: '2026-11-08T10:01:00Z', ...extra })

const taskRun = (latest: Attempt | null, extra: Partial<TaskRun> = {}): TaskRun => ({
  task: 1, author_waiting: false, confirmation: null, done: false, done_at: null, done_by: null, stands_over: null,
  no_longer_holds: false, done_reason: null, latest, needs: [], set_aside: null,
  start: { clash: [], allowed: true, code: null, reason: null },
  executor: { harness: 'claude-code', model: 'opus', effort: null, chosen_at: 'now', chosen_by: 'person' },
  ...extra,
})

const turn = (extra: Partial<Operation>): Operation => ({ ...completedOperation(null), ...extra })
const failedTurn = (stop_cause: Operation['stop_cause'], extra: Partial<Operation> = {}) =>
  turn({ status_kind: 'Failed', stop_cause, ...extra })

async function open(run: TaskRun, operations: Operation[], language: 'en' | 'ar' = 'en'): Promise<TestApp> {
  const person: Person = { name: null, aylul_calls_me: null, language, theme: 'system', updated_at: null }
  app = await startApp(PAGE, answers({ taskRun: run, operations, person }), person)
  await until(() => app!.container.querySelector('header h1') !== null)
  return app
}

const why = () => document.querySelector<HTMLElement>('header [data-attempt-end]')
const whyOf = async () => {
  await until(() => why() !== null)
  return why()!
}

describe('a try that did not finish', () => {
  it('signed out: says so and how to sign in, in the conversation\'s words, with a way on', async () => {
    const a = await open(taskRun(attempt({ reason: SIGNED_OUT })), [failedTurn('sign_in', { failure_reason: SIGNED_OUT })])
    const said = await whyOf()
    await until(() => said.textContent!.includes('Claude Code is signed out'))
    expect(said.querySelector('code')?.textContent).toBe('claude auth login')
    expect(said.textContent).toContain('Try again')
    // There is no message to send here.
    expect(said.textContent).not.toContain('send the message')
    expect(said.querySelector('details')?.textContent).toContain(SIGNED_OUT)
    expect(a.button('Try again')?.disabled).toBe(false)
  })

  it('says it in Arabic', async () => {
    const a = await open(taskRun(attempt({ reason: SIGNED_OUT })), [failedTurn('sign_in', { failure_reason: SIGNED_OUT })], 'ar')
    const said = await whyOf()
    await until(() => said.textContent!.includes('Claude Code يحتاج تسجيل الدخول'))
    expect(said.textContent).toContain('أعد المحاولة')
    expect(said.textContent).toContain('لم يترك المنفِّذ ملفات معدّلة.')
    expect(a.button('أعد المحاولة')).toBeDefined()
  })

  it('a turn that ended by itself with nothing saved is told as that, never in the daemon\'s own words', async () => {
    for (const [language, words] of [['en', 'The executor ended without a commit'], ['ar', 'انتهى المنفِّذ دون حفظ عمله']] as const) {
      const a = await open(taskRun(attempt({ reason: 'ended without a commit' })), [turn({ status_kind: 'Completed' })], language)
      const said = await whyOf()
      expect(said.textContent).toContain(words)
      expect(said.querySelector('details')).toBeNull()
      a.unmount()
    }
  })

  it('an error nothing is known of shows the recorded reason without a press', async () => {
    await open(taskRun(attempt({ reason: 'the agent closed the pipe' })), [failedTurn('other', { failure_reason: 'the agent closed the pipe' })])
    const said = await whyOf()
    expect(said.textContent).toContain('The executor stopped with an error')
    expect(said.querySelector('details')?.open).toBe(true)
    expect(said.querySelector('details')?.textContent).toContain('the agent closed the pipe')
  })

  it('a try that never reached its agent says the recorded reason too', async () => {
    await open(taskRun(attempt({ operation_id: null, reason: 'the working folder is gone' })), [])
    expect((await whyOf()).textContent).toContain('the working folder is gone')
  })

  it('a restart is not called an error', async () => {
    await open(taskRun(attempt({ state: 'interrupted' })), [turn({ status_kind: 'Interrupted', stop_cause: 'restart' })])
    const said = await whyOf()
    expect(said.textContent).toContain('A restart cut the executor')
    expect(said.textContent).not.toContain('error')
  })

  it.each([
    ['nothing', null, 'The executor left no changed files.'],
    ['files set aside', { files: [{ path: 'a', state: 'cleaned' as const }, { path: 'b', state: 'kept' as const }] },
      'What it changed is set aside (2 files), with anything you wrote in the same files, and comes back when you try again.'],
    ['files git could not copy', { files: [{ path: 'a', state: 'left' as const }] },
      'What it changed is still in the project folder (1 file).'],
    ['one file of its own beside one that may be the person\'s',
      { files: [{ path: 'a', state: 'cleaned' as const }, { path: 'b', state: 'unproven' as const }] },
      'What it changed is set aside (1 file)'],
    ['only a file that may be the person\'s', { files: [{ path: 'b', state: 'unproven' as const }] },
      'by you or by a command it ran: 1 file.'],
  ] as const)('says what is kept: %s', async (_name, saved, words) => {
    await open(taskRun(attempt({ saved: saved && { ...saved, files: [...saved.files], saved_at: 'now', restored_at: null, skipped: false } })),
      [turn({ status_kind: 'Completed' })])
    expect((await whyOf()).textContent).toContain(words)
  })

  it('says nothing of what is kept while the files are still being set aside', async () => {
    await open(taskRun(attempt(), { start: { clash: [], allowed: false, code: 'task_busy', reason: 'busy' } }), [turn({ status_kind: 'Completed' })])
    const said = await whyOf()
    expect(said.textContent).not.toContain('left no changed files')
    // Nor does it send the person to a button that refuses.
    expect(said.textContent).not.toContain('Try again')
  })

  it('does not wait for the author of the plan: there is no result to judge', async () => {
    const a = await open(taskRun(attempt(), { author_waiting: true }), [turn({ status_kind: 'Completed' })])
    await whyOf()
    expect(a.text()).not.toContain('Result waits for its external author')
  })

  it('a task marked done says nothing of the try that failed before', async () => {
    const a = await open(taskRun(attempt(), { done: true }), [turn({ status_kind: 'Completed' })])
    await act(async () => { await new Promise(resolve => setTimeout(resolve, 30)) })
    expect(why()).toBeNull()
    expect(a.button('Start')).toBeDefined()
  })
})

describe('the page around it', () => {
  it('a first start is a start', async () => {
    const a = await open(taskRun(null), [])
    expect(a.button('Start')).toBeDefined()
    expect(a.button('Try again')).toBeUndefined()
  })

  it('keeps the number and the title apart, so the T never turns an Arabic title around', async () => {
    const title = 'أصلح الحجز المزدوج في src/a.tsx'
    const person: Person = { name: null, aylul_calls_me: null, language: 'ar', theme: 'system', updated_at: null }
    app = await startApp(PAGE, answers({ plan: planFixture({ tasks: [planTask(1, title)] }), taskRun: taskRun(null), person }), person)
    await until(() => app!.container.querySelector('header h1') !== null)
    const heading = app.container.querySelector('header h1')!
    expect(heading.textContent).toBe(`T1 · ${title}`)
    expect(heading.hasAttribute('dir')).toBe(false)
    expect([...heading.querySelectorAll('bdi')].map(part => part.textContent)).toEqual(['T1', title])
  })

  it('hides the focus of nothing a keyboard reaches', async () => {
    const a = await open(taskRun(attempt()), [turn({ status_kind: 'Completed' })])
    await whyOf()
    const hidden = [...a.container.querySelectorAll('main .outline-none')].filter(element => !/focus(-visible)?:(ring|border)-/.test(element.className))
    expect(hidden.map(element => element.textContent)).toEqual([])
  })
})
