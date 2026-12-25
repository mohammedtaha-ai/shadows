// @vitest-environment happy-dom
//
// Files of a task that lie outside the person's folder: the page names them and gives them back.

import { act } from 'react'
import { afterEach, describe, expect, it } from 'vitest'
import type { SetAside, TaskRun } from '@/api/runs'
import { attemptFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type TestApp, startApp, until } from '@/test/test-app'

const PAGE = '/projects/p1/workflows/w1/versions/1/tasks/1'
const PUT_BACK = 'POST /api/attempts/a1/put-back'
const LIES: SetAside = { attempt_id: 'a1', number: 1, files: ['web/a.txt', 'web/b.txt'], saved_at: '2026-12-24T09:30:00Z', clash: [] }

let app: TestApp | null = null
afterEach(() => {
  app?.unmount()
  app = null
})

const taskRun = (set_aside: SetAside | null): TaskRun => Object.assign({
  task: 1, author_waiting: false, confirmation: null, done: true, done_at: '2026-12-24T10:00:00Z', done_by: 'person', stands_over: 'no_commit',
  no_longer_holds: false, done_reason: 'Not needed after all.', latest: attemptFixture({ state: 'stopped' }), needs: [],
  start: { clash: [], allowed: true, code: null, reason: null },
  executor: { harness: 'claude-code', model: 'opus', effort: null, chosen_at: 'now', chosen_by: 'person' },
} satisfies Omit<TaskRun, 'set_aside'>, { set_aside }) as TaskRun

const block = () => document.querySelector<HTMLElement>('header section[aria-label="Files set aside"]')

describe('files set aside', () => {
  it('names them and since when on a done task too, and puts them back when asked', async () => {
    let now = taskRun(LIES)
    const a = (app = await startApp(PAGE, { ...answers({ taskRun: () => Response.json(now) }), [PUT_BACK]: () => {
      now = taskRun(null)
      return Response.json(now.latest)
    } }))
    await until(() => block() !== null)
    for (const said of ['2 files', '2026', 'web/a.txt', 'web/b.txt']) expect(block()!.textContent).toContain(said)
    await act(async () => { a.button('Put them back')!.click() })
    await until(() => block() === null)
    expect(a.calls).toContain(PUT_BACK)
    expect(a.text()).toContain('They are back in your folder')
  })

  it('names the file that changed since, and offers no way back over it', async () => {
    let now = taskRun(LIES)
    const a = (app = await startApp(PAGE, { ...answers({ taskRun: () => Response.json(now) }), [PUT_BACK]: () => {
      now = taskRun({ ...LIES, clash: [{ path: 'web/a.txt', why: 'changed' }] })
      return Response.json({ code: 'saved_clash', reason: 'cannot be put back: web/a.txt' }, { status: 409 })
    } }))
    await until(() => a.button('Put them back') !== undefined)
    await act(async () => { a.button('Put them back')!.click() })
    await until(() => a.button('Put them back') === undefined)
    expect(block()!.textContent).toContain('web/a.txt · Changed in the folder')
    // Its saved copy can still be read.
    expect(block()!.querySelector('code')?.textContent).toBe('git show refs/shadows/saved/a1:./<path>')
    expect(a.text()).not.toContain('They are back in your folder')
  })
})
