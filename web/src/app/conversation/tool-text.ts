// Distinguish entries by kind rather than text so tool output cannot masquerade as a card.

import { readProjectChange } from '@/api/project-changes'
import type { AgentNotice, RecheckNotice } from '@/api/runs'
import type { ThreadEntry } from '@/api/threads'
import { type SubagentCard, readAgentNotice, readRecheckNotice, readSubagentCard } from '@/stream'
import { activityMessages } from './activity-messages'
import { inEnglish, type Say } from './say'

type Key = keyof (typeof activityMessages)['en']
const english = inEnglish(activityMessages)

/** Shadows' tools that read as a sentence; `plan_show` adds no line, its plan card shows the result. */
const SENTENCES: ReadonlySet<string> = new Set([
  'workflow_list', 'workflow_get', 'task_get', 'draft_start', 'plan_edit', 'agreement_edit',
  'agreement_get', 'agreement_list', 'agreement_review', 'agreement_start', 'map_approve',
  'map_propose', 'outline', 'plan_approve', 'roadmap_approve', 'roadmap_propose', 'vision_approve',
  'vision_propose', 'where_is', 'who_uses', 'workspace_get',
])

/** How a tool titled `title` reads: a sentence for Shadows' tools, its title
 * for any other, `null` when it adds no line of its own. */
export function toolText(title: string, say: Say<Key> = english): string | null {
  const name = /^mcp__shadows__(\w+)/.exec(title)?.[1]
  if (name === undefined) return title
  if (name === 'plan_show') return null
  if (!SENTENCES.has(name)) return say('toolOther', { name })
  return say(`tool_${name}` as Key)
}

export function subagentOf(entry: ThreadEntry): SubagentCard | null {
  if (entry.kind !== 'Subagent' || entry.card === null) return null
  try {
    return readSubagentCard(entry.card)
  } catch {
    return null
  }
}

/** A notice: a message whose author is an Executor or Shadows, never decided from its text.
 * `card` is null when the entry has none or it cannot be read (Shadows' notices carry none an attempt reads). */
export function noticeOf(entry: ThreadEntry):
  { card: AgentNotice | null; recheck: RecheckNotice | null; sender: 'Executor' | 'Shadows' } | null {
  if (entry.kind !== 'UserMessage') return null
  if (entry.author.kind === 'Shadows') return { card: null, recheck: readRecheckNotice(entry.card), sender: 'Shadows' }
  if (entry.author.kind !== 'Executor') return null
  return { card: readAgentNotice(entry.card), recheck: null, sender: 'Executor' }
}

/** An entry that adds no line: a tool call whose result is another entry, and a note of a change that a later card tells. */
export function silent(entry: ThreadEntry): boolean {
  return (entry.kind === 'ToolCall' && toolText(entry.body) === null)
    || (entry.kind === 'ProjectChange' && readProjectChange(entry.card).own?.told === true)
}

/** What an entry's Copy puts on the clipboard: the text as it reads, not its wrapping. A tool
 * call is never an entry row; its group copies its steps' lines. */
export function copyText(entry: ThreadEntry): string {
  const notice = noticeOf(entry)
  if (notice !== null) return notice.card !== null && 'message' in notice.card
    ? notice.card.reply ?? notice.card.reason ?? entry.body
    : notice.card?.report ?? notice.card?.reason ?? entry.body
  const card = subagentOf(entry)
  return card === null ? entry.body : (card.report ?? card.title)
}
