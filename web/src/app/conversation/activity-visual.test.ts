import { expect, it } from 'vitest'
import { entryOfKind } from '@/test/contract-fixtures'
import { activityOf, askedIn, asksForTurn, matchingPermission, type ActivityFacts } from './activity-visual'
import type { Status, Turn } from './turn-state'

const turn = (status: Status, extra: Partial<Turn> = {}): Turn => ({ id: 'op1', status, stopRequested: false, endedAt: null, seq: 1, ...extra })
const running: ActivityFacts = {
  running: turn('Running'), latest: turn('Running'), live: true, ended: false,
  waiting: false, busy: false, writing: false, thinking: false,
}
const none: ActivityFacts = { ...running, running: null, latest: null }

it('prioritizes live approval over tool over writing', () => {
  const all = { ...running, waiting: true, busy: true, writing: true }
  expect(activityOf(all)).toBe('waiting')
  expect(activityOf({ ...all, waiting: false })).toBe('tool')
  expect(activityOf({ ...all, waiting: false, busy: false })).toBe('writing')
  expect(activityOf({ ...running, thinking: true })).toBe('thinking')
  expect(activityOf({ ...running, running: turn('Pending') })).toBe('thinking')
  expect(activityOf(running)).toBe('idle')
})

it('claims nothing live for a stopped, disconnected or ended turn', () => {
  const busy = { ...running, waiting: true, busy: true, writing: true, thinking: true }
  expect(activityOf({ ...busy, running: turn('Running', { stopRequested: true }) })).toBe('idle')
  expect(activityOf({ ...busy, live: false })).toBe('idle')
  expect(activityOf({ ...busy, ended: true })).toBe('idle')
})

it('maps the newest finished turn and keeps the rest quiet', () => {
  const finished = (status: Status) => activityOf({ ...none, latest: turn(status) })
  expect(finished('Completed')).toBe('completed')
  expect(finished('Failed')).toBe('error')
  expect(finished('Interrupted')).toBe('idle')
  expect(finished('Cancelled')).toBe('idle')
  expect(activityOf(none)).toBe('idle')
})

it('matches a permission only in its own thread and request, and for its own turn', () => {
  const asked = { ...entryOfKind('p1', 'PermissionAsked', 'Run it'), card: { request_id: 'r1' } }
  const request = { project_id: 'p1', details: {}, request_id: 'r1', thread_id: 't1', agent: 'work', title: 'Run it', options: [], asked_at: '2026-11-01T12:00:00Z' }
  expect(matchingPermission(asked, [request])).toBe(request)
  expect(matchingPermission(asked, [{ ...request, thread_id: 't2' }])).toBeUndefined()
  expect(matchingPermission(asked, [{ ...request, request_id: 'r2' }])).toBeUndefined()
  expect(matchingPermission({ ...asked, card: null }, [request])).toBeUndefined()
  expect(asksForTurn(asked, turn('Running'))).toBe(true)
  expect(asksForTurn({ ...asked, operation_id: 'old' }, turn('Running'))).toBe(false)
  expect(asksForTurn({ ...asked, operation_id: null }, turn('Running'))).toBe(true)
  expect(asksForTurn(asked, null)).toBe(false)
})

it('a thread nobody answers from here waits by its own entries, until one settles the request', () => {
  const asked = { ...entryOfKind('p1', 'PermissionAsked', 'Run it'), card: { request_id: 'r1' } }
  const other = { ...entryOfKind('p2', 'PermissionAsked', 'Delete it'), card: { request_id: 'r2' } }
  const refused = { ...entryOfKind('p3', 'PermissionRefused', 'Delete it'), card: { request_id: 'r2' } }
  expect(askedIn([asked, other, refused], turn('Running'))).toEqual(['Run it'])
  expect(askedIn([asked], null)).toEqual([])
})
