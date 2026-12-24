import { beforeEach, expect, it, vi } from 'vitest'

type Drafts = typeof import('./kept-drafts')
let drafts: Drafts
// The words live as long as the module: each test starts a tab of its own.
beforeEach(async () => {
  vi.resetModules()
  drafts = await import('./kept-drafts')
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

it('moving a draft keeps what already waits at the other place', () => {
  drafts.keepText('plan', 'with the plan')
  expect(drafts.moveDraft('plan', 'plain')).toBe(true)
  expect(drafts.keptDraft('plan')).toBeUndefined()
  expect(drafts.keptDraft('plain')?.text).toBe('with the plan')

  drafts.keepText('plan', 'again')
  expect(drafts.moveDraft('plan', 'plain')).toBe(false)
  expect(drafts.keptDraft('plain')?.text).toBe('with the plan\n\nagain')
})
