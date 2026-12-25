// @vitest-environment happy-dom
//
// A change the agent made in a copy: nothing of it is in the person's files before they take it in.

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { ThreadEntry } from '@/api/threads'
import type { Work } from '@/api/works'
import { entryOfKind } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type Answer, dialogButton, startApp, type TestApp, until } from '@/test/test-app'
import { preparedFixture, workAnswers, workFixture } from '@/test/work-fixtures'

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined })

const RESULT = 'bbbbbbbbbbbb'
const left = (over: NonNullable<ThreadEntry['card']> = {}): ThreadEntry => ({
  ...entryOfKind('c2', 'ProjectChange', 'Renamed the title'),
  card: { paths: ['orders.ts', 'notes.md'], reason: 'Renamed the title', noted: true, tier: 'ordinary', reasons: [], own: { work: 'k1', result: RESULT }, ...over },
})
const work = (over: Partial<Work> = {}) => workFixture({ owner: { kind: 'thread', thread_id: 't1' }, ...over })
const sent = (path: string) => app!.calls.filter(call => call === path).length
const TAKE = 'Take it into my files'

async function open(entries: ThreadEntry[], of: Work = work(), more: Record<string, Answer> = {}) {
  app = await startApp('/projects/p1/threads/t1', { ...workAnswers({ work: of }), ...answers({ entries }), ...more })
  await until(() => document.querySelector('[data-work-state]') !== null || document.body.textContent.includes('further down'))
}

it('goes into the files on one press, and says so', async () => {
  let taken = false
  await open([left()], work(), {
    'GET /api/works/k1': () => Response.json(work(taken ? { state: 'applied', applied_commit: 'cccccccccccc' } : {})),
    'POST /api/works/accept': () => { taken = true; return Response.json({ kind: 'applied', commit: 'cccccccccccc', works: ['k1'] }) },
  })
  expect(document.body.textContent).toContain('Your own files are as they were')
  await act(async () => app!.button(TAKE)!.click())
  await until(() => document.querySelector('[data-work-state="applied"]') !== null)
  expect(sent('POST /api/works/accept')).toBe(1)
  expect(document.querySelector('[role="dialog"]')).toBeNull()
  expect(app!.button(TAKE)).toBeUndefined()
})

it('asks once more when something else would come in with it', async () => {
  await open([left()], work(), {
    'POST /api/projects/p1/works/prepare': { kind: 'ready', prepared: preparedFixture({ takes: ['k2', 'k1'] }) },
  })
  await act(async () => app!.button(TAKE)!.click())
  await until(() => dialogButton('Accept') !== undefined)
  expect(sent('POST /api/works/accept')).toBe(0)
})

it('leads to the review of a dangerous change instead of taking it in', async () => {
  await open([left({ tier: 'guarded', reasons: [{ rule: 'access', path: 'orders.ts' }] })])
  expect(app!.button(TAKE)).toBeUndefined()
  const review = [...document.querySelectorAll('a')].find(link => link.textContent === 'Open the review')
  expect(review?.getAttribute('href')).toBe('/projects/p1/works/k1')
})

it('offers nothing on the card of an earlier state, or of another conversation', async () => {
  await open([left({ own: { work: 'k1', result: 'aaaaaaaaaaaa' } })])
  expect(app!.button(TAKE)).toBeUndefined()
  app!.unmount()
  await open([left()], work({ owner: { kind: 'thread', thread_id: 't9' } }))
  expect(app!.button(TAKE)).toBeUndefined()
  expect(app!.button('Not this')).toBeUndefined()
})

it('draws the turn’s card alone, without the notes it tells', async () => {
  const note: ThreadEntry = {
    ...entryOfKind('c1', 'ProjectChange', 'Renamed the title'),
    card: { paths: ['orders.ts'], reason: 'Renamed the title', noted: true, written: false, tier: 'ordinary', reasons: [], own: { work: 'k1', told: true } },
  }
  await open([note, left()])
  expect(document.querySelectorAll('section[aria-label="Project change"]')).toHaveLength(1)
  expect(document.body.textContent).not.toContain('said it would change')
})

it('says which rule keeps it waiting where the project takes results in by itself, and why it is apart', async () => {
  const arabic = { name: null, aylul_calls_me: null, language: 'ar', theme: 'system', updated_at: null } as const
  const held = async (reason: Work['reason'], apart: string) => {
    app?.unmount()
    app = await startApp('/projects/p1/threads/t1', {
      ...workAnswers({ work: work({ reason }) }),
      ...answers({ entries: [left({ own: { work: 'k1', result: RESULT, apart } })], person: arabic }),
    }, arabic)
    await until(() => document.querySelector('[data-held]') !== null)
    return app.text()
  }
  const rule = await held({ kind: 'policy', rule: { rule: 'no_policy' } }, 'permission_ended')
  expect(rule).toContain('لا قواعد مكتوبة بعد')
  expect(rule).toContain('إذنك بالكتابة في ملفاتك انتهى')
  expect(app!.button('أدخِله إلى ملفاتي')).toBeDefined()
  expect(await held({ kind: 'no_checks' }, 'other_files')).toContain('لا فحص يقول عنه شيئًا')
})
