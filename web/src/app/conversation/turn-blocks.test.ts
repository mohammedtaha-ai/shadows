import { describe, expect, it } from 'vitest'
import type { ThreadEntry } from '@/api/threads'
import { agentEntry, entryOfKind, toolEntry, userEntry } from '@/test/contract-fixtures'
import type { Row, ToolStep } from './activity-rows'
import { type Block, turnBlocks } from './turn-blocks'

const entryRow = (entry: ThreadEntry): Row => ({ kind: 'entry', entry })

function toolRow(entry: ThreadEntry): Row {
  const step: ToolStep = {
    callId: null,
    key: entry.id, ordinal: entry.ordinal, tool: null, kind: null, title: entry.body, sentence: null,
    target: null, lines: null, status: 'completed', added: null, removed: null, diff: null,
    error: null, startedAt: null, finishedAt: null,
  }
  return { kind: 'tools', key: entry.id, steps: [step] }
}

const notice = (id: string): ThreadEntry => ({
  ...entryOfKind(id, 'UserMessage', 'instructions'),
  author: { kind: 'Executor', id: 'x1' },
})

const shape = (blocks: Block[]) =>
  blocks.map((b) => (b.kind === 'row' ? (b.row.kind === 'entry' ? b.row.entry.id : b.row.kind) : `turn(${b.inside.length})`))

describe('turnBlocks', () => {
  it('a_finished_turn_folds_its_notice_and_tools_and_keeps_its_final_answer', () => {
    const n = notice('n1')
    const t1 = toolEntry('t1', 'Read a.ts')
    const t2 = toolEntry('t2', 'Read b.ts')
    const final = agentEntry('a2', 'All done.')
    const entries = [n, t1, t2, final]
    const rows = [entryRow(n), toolRow(t1), toolRow(t2), entryRow(final)]
    const blocks = turnBlocks(rows, null, entries)
    expect(shape(blocks)).toEqual(['turn(3)', 'a2'])
    const box = blocks[0]
    expect(box?.kind === 'turn' && box.summary).toEqual({ notices: [{ card: null, recheck: null, sender: 'Executor' }], tools: 2 })
  })

  it('a_reported_conflict_is_never_folded_away', () => {
    const conflict = { attempt_id: 'a9', expected: 'one', observed: 'two', evidence: [] }
    const n: ThreadEntry = { ...notice('n1'), card: { workflow_id: 'w1', version: 1, task: 1, title: 'Login', attempt: 1, attempt_id: 'a9',
      model: 'sonnet', outcome: 'stopped', commit: null, report: null, reason: null, last_addition: false, conflict } }
    const t1 = toolEntry('t1', 'Read a.ts')
    const final = agentEntry('a2', 'I corrected the plan.')
    expect(shape(turnBlocks([entryRow(n), toolRow(t1), entryRow(final)], null, [n, t1, final]))).toEqual(['n1', 'turn(1)', 'a2'])
  })

  it('the_planner_text_between_tools_stays_outside_and_splits_the_box', () => {
    const n = notice('n1')
    const t1 = toolEntry('t1', 'Read a.ts')
    const note = agentEntry('a1', 'Let me look.')
    const t2 = toolEntry('t2', 'Read b.ts')
    const t3 = toolEntry('t3', 'Read c.ts')
    const final = agentEntry('a2', 'All done.')
    const entries = [n, t1, note, t2, t3, final]
    const rows = [entryRow(n), toolRow(t1), entryRow(note), toolRow(t2), toolRow(t3), entryRow(final)]
    const blocks = turnBlocks(rows, null, entries)
    expect(shape(blocks)).toEqual(['turn(2)', 'a1', 'turn(2)', 'a2'])
    const [first, , second] = blocks
    expect(first?.kind === 'turn' && first.summary).toEqual({ notices: [{ card: null, recheck: null, sender: 'Executor' }], tools: 1 })
    expect(second?.kind === 'turn' && second.summary).toEqual({ notices: [], tools: 2 })
    expect(first?.kind === 'turn' && second?.kind === 'turn' && first.key !== second.key).toBe(true)
  })

  it('only_the_last_box_of_a_running_turn_is_live', () => {
    const t1 = toolEntry('t1', 'Read a.ts')
    const note = agentEntry('a1', 'Let me look.')
    const t2 = toolEntry('t2', 'Read b.ts')
    const entries = [t1, note, t2]
    const blocks = turnBlocks([toolRow(t1), entryRow(note), toolRow(t2)], 'op1', entries)
    expect(shape(blocks)).toEqual(['turn(1)', 'a1', 'turn(1)'])
    const [first, , second] = blocks
    expect(first?.kind === 'turn' && first.live).toBe(false)
    expect(second?.kind === 'turn' && second.live).toBe(true)
  })

  it('a_turn_with_no_activity_has_no_box', () => {
    const u = userEntry('u1', 'hello')
    const a = agentEntry('a1', 'hi')
    expect(shape(turnBlocks([entryRow(u), entryRow(a)], null, [u, a]))).toEqual(['u1', 'a1'])
  })

  it('a_proposal_card_stays_outside_the_box', () => {
    const t = toolEntry('t1', 'Read a.ts')
    const vision = entryOfKind('v1', 'VisionProposal', 'a vision')
    const answer = agentEntry('a1', 'Here it is.')
    const blocks = turnBlocks([toolRow(t), entryRow(vision), entryRow(answer)], null, [t, vision, answer])
    expect(shape(blocks)).toEqual(['turn(1)', 'v1', 'a1'])
  })

  it('the_person_prompt_stays_above_the_box', () => {
    const u = userEntry('u1', 'do it')
    const t = toolEntry('t1', 'Read a.ts')
    const blocks = turnBlocks([entryRow(u), toolRow(t)], null, [u, t])
    expect(shape(blocks)).toEqual(['u1', 'turn(1)'])
  })

  it('a_message_steered_in_mid_turn_stays_where_it_was_sent', () => {
    const n = notice('n1')
    const t1 = toolEntry('t1', 'Read a.ts')
    const steer = userEntry('u2', 'approve it')
    const t2 = toolEntry('t2', 'Read b.ts')
    const final = agentEntry('a1', 'Approved.')
    const entries = [n, t1, steer, t2, final]
    const rows = [entryRow(n), toolRow(t1), entryRow(steer), toolRow(t2), entryRow(final)]
    const blocks = turnBlocks(rows, 'op1', entries)
    expect(shape(blocks)).toEqual(['turn(2)', 'u2', 'turn(1)', 'a1'])
    const [first, , second] = blocks
    expect(first?.kind === 'turn' && first.live).toBe(false)
    expect(second?.kind === 'turn' && second.live).toBe(true)
  })
})
