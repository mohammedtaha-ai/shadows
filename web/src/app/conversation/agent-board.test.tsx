// @vitest-environment happy-dom
//
// Agent Mode: the switch shows the board and back; the board lists the real
// steps and task list, counted, never as a percent; the stages are planned.

import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it } from 'vitest'
import type { TodoItem, ToolFrame } from '@/stream'
import { entryOfKind, toolCardEntry, toolCardFixture, userEntry } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type TestApp, startApp, until } from '@/test/test-app'
import { AgentBoard } from './agent-board'

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

const items: TodoItem[] = [
  { content: 'Read the code', status: 'completed' },
  { content: 'Write the fix', status: 'in_progress' },
]

const props = {
  title: 'Fix it',
  projectName: 'Demo',
  agentLabel: 'Claude Code',
  modelLabel: 'Sonnet',
  tools: {},
  todos: {},
  subagents: [],
  running: null,
  latest: null,
  thinking: false,
  label: undefined,
  context: null,
  onOpenSubagent: () => {},
}

function draw(node: React.ReactNode) {
  const host = document.createElement('div')
  document.body.append(host)
  const root = createRoot(host)
  act(() => root.render(node))
  return host
}

let app: TestApp | null = null
afterEach(() => {
  app?.unmount()
  app = null
  document.body.replaceChildren()
})

describe('AgentBoard', () => {
  it('lists the real steps and the task list, with a count of finished steps and no percent', () => {
    const host = draw(
      <AgentBoard
        {...props}
        entries={[
          userEntry('u1', 'Fix the bug'),
          toolCardEntry('c1', 'Read a.ts', toolCardFixture({ id: 'a', target: 'a.ts' })),
          toolCardEntry('c2', 'npm test', toolCardFixture({ id: 'b', kind: 'execute', status: 'failed', target: null })),
          { ...entryOfKind('l1', 'TodoList', 'x', 'op1'), card: { entries: items } },
        ]}
      />,
    )
    expect(host.textContent).toContain('Fix the bug')
    expect(host.textContent).toContain('1 of 2 steps done')
    expect(host.querySelector('[aria-label="Agent execution"]')?.textContent).not.toMatch(/\d+%/)
    expect(host.querySelectorAll('[aria-label="Agent execution"] li').length).toBe(2)
    expect(host.textContent).toContain('Tasks · 1 of 2 done')
  })

  it('shows the activity as a still badge mark, with no animated tail and the counts unchanged', () => {
    const running = { id: 'op1', status: 'Running', stopRequested: false, endedAt: null, seq: 1 } as const
    const host = draw(
      <AgentBoard
        {...props} running={running} latest={running}
        activity={{ state: 'tool', operationId: 'op1', showTail: true }}
        entries={[userEntry('u1', 'Fix the bug'), toolCardEntry('c1', 'Read a.ts', toolCardFixture({ id: 'a', target: 'a.ts' }))]}
      />,
    )
    const marks = host.querySelectorAll('svg[data-activity]')
    expect(marks).toHaveLength(1)
    expect(marks[0]?.getAttribute('width')).toBe('16')
    expect(host.querySelector('[data-activity-tail]')).toBeNull()
    expect(host.textContent).toContain('Running')
    expect(host.textContent).toContain('1 of 1 steps done')
  })

  it('with no steps shows an empty state and no percent', () => {
    const host = draw(<AgentBoard {...props} entries={[userEntry('u1', 'Hello')]} />)
    expect(host.textContent).toContain('No tool steps in this conversation yet')
    expect(host.textContent).not.toMatch(/\d+%/)
  })

  it("lists the turn's tool calls as the stream sent them, else an empty state", () => {
    const frame = (id: string, startedAt: string, rest: Partial<ToolFrame>): ToolFrame => ({
      op: 'op1',
      id,
      tool: null,
      kind: 'other',
      title: id,
      target: null,
      lines: null,
      status: 'in_progress',
      startedAt,
      ...rest,
    })
    const tools = {
      b: frame('b', '2026-11-02T10:00:02Z', { tool: 'Bash', kind: 'execute', status: 'failed' }),
      a: frame('a', '2026-11-02T10:00:01Z', { tool: 'Read', kind: 'read', status: 'completed' }),
      c: frame('c', '2026-11-02T10:00:03Z', { kind: 'fetch' }),
    }
    const host = draw(<AgentBoard {...props} tools={tools} entries={[]} />)
    const rows = [...host.querySelectorAll('[aria-label="Active tools"] li')].map((li) => li.textContent)
    expect(rows).toEqual(['Read· completed', 'Bash· failed', 'fetch· in_progress'])
    expect(host.querySelector('[aria-label="Active tools (planned)"]')).toBeNull()

    const empty = draw(<AgentBoard {...props} entries={[]} />)
    expect(empty.querySelector('[aria-label="Active tools"]')?.textContent).toContain(
      'No tool calls in this turn.',
    )
  })

  it('marks the stepper planned and inert', () => {
    const host = draw(<AgentBoard {...props} entries={[]} />)
    const planned = host.querySelector('[aria-label="Run stages (planned)"]')
    expect(planned?.textContent).toContain('Planned')
    expect(planned?.querySelector('[inert]')).not.toBeNull()
    expect(planned?.querySelector('[aria-label*="Done"]')).toBeNull()
  })
})

describe('the Planner conversation', () => {
  it('shows the messages while the mode switch is hidden', async () => {
    const a = (app = await startApp(
      '/projects/p1/threads/t1',
      answers({ entries: [userEntry('u1', 'Plan the thing')] }),
    ))
    await until(() => a.container.textContent.includes('Plan the thing'))
    expect(a.container.querySelector('[role="group"][aria-label="Mode"]')).toBeNull()
    expect(a.container.querySelector('[aria-label="Agent execution"]')).toBeNull()
  })
})
