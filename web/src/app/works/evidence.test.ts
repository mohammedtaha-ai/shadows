import { expect, it } from 'vitest'
import { type CheckRow, claimsOf, type Evidence } from './evidence'
import { verdictOf } from './verdict'

const row = (id: string, over: Partial<CheckRow> = {}): CheckRow => ({
  id, for_task: 1, run: ['npm', 'test'], by_shadows: false, outcome: 'passed', proved_nothing: false, checked_commit: 'same',
  truncated: false, ...over,
} as CheckRow)

const evidence = (rows: CheckRow[], over: Partial<Evidence> = {}): Evidence => ({
  task: {
    number: 1,
    acceptance: [{ number: 1, text: 'The order is saved' }, { number: 2, text: 'A wrong price is refused' }],
    contract: { checks: [
      { id: 'c1', run: ['npm', 'test'], proves: [1, 2] },
      { id: 'c2', run: ['npm', 'run', 'price'], proves: [2] },
    ] },
  },
  rows, running: false, changedSince: false, ...over,
})
const proofs = (given: Evidence) => claimsOf(given).map(claim => claim.proof)
const ready = { state: 'ready', reason: null, applied_commit: null, accepted_over: null, taken_over_at: null } as const
const verdict = (given: Evidence, beyond = false) => verdictOf(ready, { claims: claimsOf(given), beyond })

it('calls a line proven only when every check that stands for it passed on these files', () => {
  expect(proofs(evidence([row('c1'), row('c2')]))).toEqual(['proven', 'proven'])
  expect(proofs(evidence([row('c1'), row('c2', { outcome: 'failed' })]))).toEqual(['proven', 'failed'])
  expect(proofs(evidence([row('c1')]))).toEqual(['proven', 'not_run'])
  expect(proofs(evidence([row('c1'), row('c2')], { changedSince: true }))).toEqual(['older_files', 'older_files'])
  expect(proofs(evidence([row('c1', { checked_commit: 'another' }), row('c2')]))).toEqual(['older_files', 'older_files'])
})

it('never calls a check that tested nothing a proof, whatever it exited with', () => {
  expect(proofs(evidence([row('c1', { proved_nothing: true }), row('c2')]))).toEqual(['proved_nothing', 'proved_nothing'])
  expect(proofs(evidence([row('c1', { proved_nothing: null }), row('c2')]))).toEqual(['proved_nothing', 'proved_nothing'])
  expect(verdict(evidence([row('c1', { proved_nothing: true }), row('c2')]))).toBe('unproven')
})

it('keeps a line no check stands for apart, and a failed check that stands for none', () => {
  const given = evidence([row('c1'), row('c2'), row('contract', { by_shadows: true, outcome: 'failed' })])
  given.task.acceptance.push({ number: 3, text: 'It is easy to read' })
  expect(proofs(given)).toEqual(['proven', 'proven', 'no_check', 'failed'])
  expect(verdict(given)).toBe('failed')
})

it('says a result is proven only when nothing in it was left out of the agreement', () => {
  const given = evidence([row('c1'), row('c2')])
  expect(verdict(given)).toBe('proven')
  expect(verdict(given, true)).toBe('beyond')
  expect(verdict(evidence([row('c1')], { running: true }))).toBe('checking')
  expect(verdictOf(ready, 'none')).toBe('files_only')
  expect(verdictOf(ready, 'unread')).toBe('unread')
  expect(verdictOf({ state: 'deleted', reason: null, applied_commit: 'abc', accepted_over: null, taken_over_at: null }, 'none')).toBe('applied')
})
