import { describe, expect, it } from 'vitest'
import { fakeChoices } from '@/test/contract-fixtures'
import {
  FrameError,
  parseCaughtUp,
  parseCommands,
  parseDurable,
  parseOptions,
  parsePlanShow,
  parseTodos,
  parseTool,
  parseUsage,
  readAttemptNotice,
  readRecheckNotice,
  readAgentNotice,
  readTodoList,
  readToolCard,
} from './frames'

describe('frames', () => {
  it('reads a durable frame with its operation, its thread, and its payload object', () => {
    const event = parseDurable(
      JSON.stringify({
        seq: 7,
        kind: 'OperationStarted',
        operation_id: 'op-1',
        thread_id: 'th-1',
        payload: { kind: 'PlannerTurn' },
      }),
    )
    expect(event).toEqual({
      seq: 7,
      kind: 'OperationStarted',
      operationId: 'op-1',
      threadId: 'th-1',
      payload: { kind: 'PlannerTurn' },
    })
  })

  it('reads an event that names no operation as null, and refuses one missing the field', () => {
    const frame = { seq: 1, kind: 'PlanningThreadCreated', thread_id: 'th-1', payload: {} }
    expect(parseDurable(JSON.stringify({ ...frame, operation_id: null })).operationId).toBeNull()
    expect(() => parseDurable(JSON.stringify(frame))).toThrow(FrameError)
  })

  it('reads caught-up as a JSON object', () => {
    expect(parseCaughtUp('{"seq":12}')).toBe(12)
    expect(() => parseCaughtUp('12')).toThrow(FrameError)
  })

  it('parses a usage frame with limits', () => {
    const u = parseUsage(
      '{"thread_id":"t1","context_used":1234,"context_window":200000,"limits":{"five_hour":{"utilization":0.25,"resets_at":1790212200},"seven_day":null,"observed_at":"2026-09-24T02:49:00Z"}}',
    )
    expect(u.contextUsed).toBe(1234)
    expect(u.limits?.fiveHour?.utilization).toBe(0.25)
    expect(u.limits?.sevenDay).toBeNull()
  })

  it('reads a usage frame that reported nothing as nulls', () => {
    const u = parseUsage('{"thread_id":"t1","context_used":null,"context_window":null,"limits":null}')
    expect(u).toEqual({ threadId: 't1', contextUsed: null, contextWindow: null, limits: null })
  })

  it('refuses a usage frame without thread_id', () => {
    expect(() => parseUsage('{"context_used":1,"context_window":2,"limits":null}')).toThrow(
      FrameError,
    )
  })

  it('parses an options frame', () => {
    const o = parseOptions(JSON.stringify({ thread_id: 't1', choices: fakeChoices }))
    expect(o.choices.models.map((m) => m.id)).toEqual(['fake-small', 'fake-large'])
  })

  it('refuses an options frame whose choices have no current settings', () => {
    const { models, efforts, modes } = fakeChoices
    const choices = { models, efforts, modes }
    expect(() => parseOptions(JSON.stringify({ thread_id: 't1', choices }))).toThrow(FrameError)
  })

  it('reads a commands frame with and without a hint', () => {
    const commands = [
      { name: 'compact', description: 'Clear history', hint: null },
      { name: 'superpowers:brainstorming', description: 'Explore', hint: '[topic]' },
    ]
    expect(parseCommands(JSON.stringify({ thread_id: 't1', commands }))).toEqual({
      threadId: 't1',
      commands,
    })
  })

  it('refuses a commands entry without a name', () => {
    const data = JSON.stringify({ thread_id: 't1', commands: [{ description: 'x', hint: null }] })
    expect(() => parseCommands(data)).toThrow(FrameError)
  })

  it('reads a plan-show frame, and refuses a place it does not know', () => {
    const frame = {
      thread_id: 't1',
      target_tab: 'tab-1',
      workflow_id: 'w1',
      version: 2,
      task_number: 4,
      place: 'side',
    }
    expect(parsePlanShow(JSON.stringify(frame))).toEqual({
      threadId: 't1',
      targetTab: 'tab-1',
      workflowId: 'w1',
      version: 2,
      taskNumber: 4,
      place: 'side',
    })
    const untargeted = parsePlanShow(
      JSON.stringify({ ...frame, target_tab: null, task_number: null }),
    )
    expect(untargeted.targetTab).toBeNull()
    expect(untargeted.taskNumber).toBeNull()
    expect(() => parsePlanShow(JSON.stringify({ ...frame, place: 'window' }))).toThrow(FrameError)
  })
})

const toolFrame = {
  op: 'op-1', id: 'c1', tool: 'Read', kind: 'read', title: 'Read a.ts', target: 'a.ts',
  lines: [1, 5], status: 'in_progress', started_at: '2026-10-31T10:00:00Z',
}
const toolCard = {
  id: 'c1', tool: 'Edit', kind: 'edit', status: 'completed', target: 'a.ts', lines: null,
  added: 1, removed: 1,
  diff: [{ path: 'a.ts', old_start: 3, new_start: 3, lines: [
    { op: 'remove', text: 'a' }, { op: 'add', text: 'b' },
  ] }],
  started_at: '2026-10-31T10:00:00Z', finished_at: '2026-10-31T10:00:02Z',
}

describe('tool and todos frames', () => {
  it('reads a tool frame, and refuses one with a status it does not know', () => {
    expect(parseTool(JSON.stringify(toolFrame))).toMatchObject({
      op: 'op-1', id: 'c1', kind: 'read', lines: [1, 5], status: 'in_progress',
      startedAt: '2026-10-31T10:00:00Z',
    })
    expect(() => parseTool(JSON.stringify({ ...toolFrame, status: 'weird' }))).toThrow(FrameError)
  })

  it('reads a todos frame, and refuses an item without content', () => {
    const ok = { op: 'op-1', entries: [{ content: 'x', status: 'pending' }] }
    expect(parseTodos(JSON.stringify(ok))).toEqual(ok)
    const bad = { op: 'op-1', entries: [{ status: 'pending' }] }
    expect(() => parseTodos(JSON.stringify(bad))).toThrow(FrameError)
  })

  it('readToolCard reads a card with its diff hunks, and returns null for a card it cannot read', () => {
    const card = readToolCard(toolCard)
    expect(card?.diff?.[0]?.lines).toHaveLength(2)
    expect(card?.error).toBeNull()
    expect(readToolCard({ ...toolCard, kind: 'nope' })).toBeNull()
    expect(readToolCard(null)).toBeNull()
  })

  it("readToolCard keeps a failed card's error", () => {
    const card = readToolCard({ ...toolCard, status: 'failed', diff: null, error: 'boom' })
    expect(card?.error).toBe('boom')
  })

  it('readTodoList returns null for a value that is not a list card', () => {
    expect(readTodoList({ entries: [{ content: 'a', status: 'completed' }] })?.entries).toHaveLength(1)
    expect(readTodoList({ entries: 'x' })).toBeNull()
    expect(readTodoList('x')).toBeNull()
  })
})

describe('readAttemptNotice', () => {
  const base = { task: 1, attempt: 2, title: 'T', model: 'm', outcome: 'failed' }
  const conflict = {
    attempt_id: 'a1', project_id: 'p', workflow_id: 'w', version: 1, task: 1, expected: 'x', observed: 'y',
    evidence: [], attempt_state: 'stopped', scope_held: false, delivery: 'delivered', created_at: 'now',
  }

  it('a_notice_keeps_its_conflict', () => {
    expect(readAttemptNotice({ ...base, conflict })?.conflict).toEqual(conflict)
  })

  it('reads_an_interrupted_notice_with_its_left_files', () => {
    const read = readAttemptNotice({ ...base, outcome: 'interrupted', left_files: ['a.rs', 'b.rs'] })
    expect(read?.outcome).toBe('interrupted')
    expect(read?.left_files).toEqual(['a.rs', 'b.rs'])
    expect(readAttemptNotice({ ...base, outcome: 'stopped', left_files: [] })?.left_files).toEqual([])
  })

  it('left_files_of_another_shape_is_null', () => {
    expect(readAttemptNotice({ ...base, outcome: 'stopped' })?.left_files).toBeNull()
    expect(readAttemptNotice({ ...base, left_files: 'a.rs' })?.left_files).toBeNull()
    expect(readAttemptNotice({ ...base, left_files: ['a.rs', 1] })?.left_files).toBeNull()
  })

  it('a_conflict_told_before_its_attempt_has_ended_is_read', () => {
    expect(readAttemptNotice({ ...base, outcome: 'running', conflict })).toMatchObject({ outcome: 'running', conflict })
  })

  it('an_ordinary_notice_has_no_conflict', () => {
    expect(readAttemptNotice(base)?.conflict).toBeUndefined()
    expect(readAttemptNotice({ ...base, conflict: 'nope' })?.conflict).toBeUndefined()
  })
})

describe('readAgentNotice', () => {
  const reply = { workflow_id: 'w1', version: 1, task: 2, title: 'Count', attempt_id: 'a1',
    message: 'Why?', reply: 'Because it counts.', reason: null }
  it('reads_reply_cards_and_preserves_failed_reply_reasons', () => {
    expect(readAgentNotice(reply)).toEqual(reply)
    const failed = { ...reply, reply: null, reason: 'Interrupted' }
    expect(readAgentNotice(failed)).toEqual(failed)
    expect(readAgentNotice({ ...reply, reply: 4 })).toBeNull()
    expect(readAgentNotice({ ...reply, task: '2' })).toBeNull()
  })
})

describe('readRecheckNotice', () => {
  it('reads_a_recheck_card_by_its_recheck_id', () => {
    const card = { plan_id: 'pl', cause_workflow_id: 'w', cause_version: 1, cause_task: 2, recheck_id: 'r1', failed: [] }
    expect(readRecheckNotice(card)).toEqual(card)
    expect(readRecheckNotice({ ...card, recheck_id: 4 })).toBeNull()
    expect(readRecheckNotice({ ...card, failed: 'x' })).toBeNull()
    expect(readRecheckNotice(null)).toBeNull()
  })
})
