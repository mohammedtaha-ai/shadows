// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { Person } from '@/api/person'
import type { WorkCare } from '@/api/runs'
import type { TaskTier } from '@/api/workflows'
import { planFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type Answer, choose, startApp, type TestApp, until } from '@/test/test-app'

const english: Person = { name: null, aylul_calls_me: null, language: 'en', theme: 'system', updated_at: null }
const CHANGE = 'Change how much care'

let app: TestApp
afterEach(() => app.unmount())

const guarded: TaskTier = {
  task: 1, tier: 'guarded', computed: 'guarded', chosen: null,
  reasons: [{ rule: 'stored_data', path: 'db/migrations/0001.sql' }, { rule: 'access', path: 'src/login.ts' }],
}
const care = () => document.querySelector('[data-care]')?.textContent ?? ''

/** The task's page over a Core that holds `tier` and takes every choice, unless `answer` answers it. */
async function open(tier: TaskTier, person = english, answer?: Answer, work?: Answer) {
  const sent: TaskTier['chosen'][] = []
  let held = tier
  app = await startApp('/projects/p1/workflows/w1/versions/1/tasks/1', {
    ...answers({ person, plan: () => Response.json(planFixture({ tiers: [held] })) }),
    'GET /api/workflows/w1/versions/1/tasks/1/care': work ?? (() => Response.json({ tier: held.tier, raised_from: null, reasons: [] })),
    'PUT /api/workflows/w1/tasks/1/tier': answer ?? (async (request: Request) => {
      const { tier: chosen } = await request.json() as { tier: TaskTier['chosen'] }
      sent.push(chosen)
      held = { ...held, chosen, tier: chosen ?? held.computed }
      return Response.json(held)
    }),
  }, person)
  await until(() => care() !== '')
  return sent
}

it.each([
  { person: english, line: 'Most care: it changes saved data', why: 'Why', also: 'it changes who gets in, or what they may do' },
  { person: { ...english, language: 'ar' }, line: 'أقصى عناية: تغيّر البيانات المحفوظة', why: 'السبب', also: 'تغيّر من يدخل أو ما يُسمح له به' },
])('says how much care a task gets and every reason for it, in $person.language', async t => {
  await open(guarded, t.person)
  expect(care()).toContain(t.line)
  await act(async () => { app.button(t.why)!.click() })
  await until(() => app.text().includes(t.also))
  expect(app.text()).toContain('src/login.ts')
})

it('lets the person choose another, and gives the task back to what its files say', async () => {
  const sent = await open(guarded)
  await choose(app, CHANGE, 'Light care')
  await until(() => care().includes('Light care: your choice'))
  expect(care()).toContain('Its files ask for: Most care')
  await choose(app, CHANGE, 'What its files say')
  await until(() => care().includes('Most care: it changes saved data'))
  expect(sent).toEqual(['words', null])
})

it('says that a lower choice stopped holding when the danger grew, and takes the same choice again', async () => {
  const sent = await open({ ...guarded, chosen: 'ordinary' })
  expect(care()).toContain('Most care: it changes saved data')
  expect(care()).toContain('Your choice, Ordinary care, no longer holds: the danger grew after it.')
  await choose(app, CHANGE, 'Ordinary care')
  await until(() => care().includes('Ordinary care: your choice'))
  expect(care()).not.toContain('no longer holds')
  expect(sent).toEqual(['ordinary'])
})

it('keeps the care that holds when a choice is refused, and says why', async () => {
  await open(guarded, english, () => Response.json({ code: 'INVALID_COMMAND', message: 'the plan is archived' }, { status: 422 }))
  await choose(app, CHANGE, 'Light care')
  await until(() => app.text().includes('the plan is archived'))
  expect(care()).toContain('Most care: it changes saved data')
})

const words: TaskTier = { task: 1, tier: 'words', computed: 'words', chosen: null, reasons: [{ rule: 'only_words' }] }
const migration: WorkCare = { tier: 'guarded', raised_from: 'words', reasons: [{ rule: 'stored_data', path: 'docs/migrations/0002.sql' }] }

it.each([
  { person: english, line: 'Most care: it changes saved data', rose: 'before it was: Light care. Look at: docs/migrations/0002.sql' },
  { person: { ...english, language: 'ar' }, line: 'أقصى عناية: تغيّر البيانات المحفوظة', rose: 'وكانت: عناية خفيفة. انظر إلى: docs/migrations/0002.sql' },
])('says that the care rose with what was changed, and shows the file, in $person.language', async t => {
  await open(words, t.person, undefined, () => Response.json(migration))
  await until(() => care().includes(t.line))
  expect(care()).toContain(t.rose)
})

it('names the choice of the person that what was changed went beyond', async () => {
  await open({ ...guarded, tier: 'ordinary', chosen: 'ordinary' }, english, undefined, () => Response.json({ ...migration, raised_from: 'ordinary' }))
  await until(() => care().includes('Most care: it changes saved data'))
  expect(care()).toContain('What was changed asks for more than your choice, Ordinary care.')
})

it('says that the change could not be read, and never that the care is enough', async () => {
  let broken = true
  await open(words, english, undefined, () => broken ? Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'git' }, { status: 500 }) : Response.json(migration))
  await until(() => app.text().includes('What the work changed could not be read, so it may need more care than this.'))
  broken = false
  const line = [...document.querySelectorAll('p')].find(one => one.textContent!.includes('What the work changed could not be read'))!
  await act(async () => { line.querySelector('button')!.click() })
  await until(() => care().includes('Most care'))
})
