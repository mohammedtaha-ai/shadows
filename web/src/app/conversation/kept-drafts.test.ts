// @vitest-environment happy-dom
import { beforeEach, expect, it, vi } from 'vitest'

type Drafts = typeof import('./kept-drafts')
let drafts: Drafts
/** The page loaded again, over the storage as it stands. */
async function reload() {
  vi.resetModules()
  drafts = await import('./kept-drafts')
}
beforeEach(async () => {
  localStorage.clear()
  await reload()
})

const choices = { harness: 'codex', role: 'planner', targets: undefined }

it('gives each place its own words and choices back, and no other place any', () => {
  drafts.keepText('a', 'for a')
  drafts.keepChoices('a', choices)
  drafts.keepText('b', 'for b')
  expect(drafts.keptDraft('a')).toEqual({ text: 'for a', choices })
  expect(drafts.keptDraft('b')?.text).toBe('for b')
  expect(drafts.keptDraft('c')).toBeUndefined()
})

it('holds choices without words as no draft', () => {
  drafts.keepChoices('a', choices)
  expect(drafts.keptDraft('a')).toBeUndefined()
})

it('a send takes the words, and a failed one puts them back', () => {
  drafts.keepText('a', 'one')
  const putBack = drafts.takeDraft('a')
  expect(drafts.keptDraft('a')).toBeUndefined()
  putBack(false)
  expect(drafts.keptDraft('a')?.text).toBe('one')
})

it('a failed send never overwrites newer words', () => {
  drafts.keepText('a', 'one')
  const putBack = drafts.takeDraft('a')
  drafts.keepText('a', 'two')
  putBack(true)
  expect(drafts.keptDraft('a')?.text).toBe('two')
})

it('a send this page still waits for is found by the next page load, unless newer words took its place', async () => {
  const attempt = { fingerprint: 'f', commandId: 'c' }
  drafts.keepText('a', 'one')
  drafts.takeDraft('a', { create: attempt, pending: attempt })
  expect(drafts.keptDraft('a')).toBeUndefined()
  await reload()
  expect(drafts.keptDraft('a')).toMatchObject({ text: 'one', create: attempt, pending: attempt })

  drafts.takeDraft('a')
  drafts.keepText('a', 'two')
  drafts.draftSent('a')
  await reload()
  expect(drafts.keptDraft('a')?.text).toBe('two')

  drafts.takeDraft('a')
  drafts.draftSent('a')
  await reload()
  expect(drafts.keptDraft('a')).toBeUndefined()
})

it('changed words are a new message, and cleared ones forget the conversation they asked for', () => {
  const attempt = { fingerprint: 'f', commandId: 'c' }
  drafts.keepText('a', 'one')
  drafts.takeDraft('a', { create: attempt, pending: attempt })(false)
  drafts.keepText('a', 'one more')
  expect(drafts.keptDraft('a')).toMatchObject({ create: attempt, pending: undefined })
  drafts.keepText('a', '')
  drafts.keepText('a', 'other')
  expect(drafts.keptDraft('a')?.create).toBeUndefined()
})

it('a broken record reads as no draft', async () => {
  drafts.keepText('a', 'one')
  const key = Object.keys(localStorage)[0]!
  for (const broken of ['{', 'null', '[]', '{"text":1,"at":1}']) {
    localStorage.setItem(key, broken)
    await reload()
    expect(drafts.keptDraft('a')).toBeUndefined()
  }
})

it('moving a draft keeps what already waits at the other place', () => {
  drafts.keepText('plan', 'with the plan')
  expect(drafts.moveDraft('plan', 'plain')).toBe(true)
  expect(drafts.keptDraft('plan')).toBeUndefined()
  expect(drafts.keptDraft('plain')?.text).toBe('with the plan')

  drafts.keepText('plan', 'again')
  expect(drafts.moveDraft('plan', 'plain')).toBe(false)
  expect(drafts.keptDraft('plain')?.text).toBe('with the plan\n\nagain')
})
