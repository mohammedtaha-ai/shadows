// Distinguish entries by kind rather than text so tool output cannot masquerade as a card.

import { tr } from '@/i18n'
import type { BranchNotice } from '@/api/branches'
import type { IntakeNotice } from '@/api/intake'
import type { AgentNotice, RecheckNotice } from '@/api/runs'
import type { ThreadEntry } from '@/api/threads'
import { type SubagentCard, readAgentNotice, readBranchNotice, readIntakeNotice, readRecheckNotice, readSubagentCard } from '@/stream'

/** Suppress plan_show's tool line because its plan card already represents the result. */
const SENTENCES: Readonly<Record<string, string | null>> = {
  workflow_list: tr('conversation.listedThePlans'),
  workflow_get: tr('conversation.readThePlan'),
  task_get: tr('conversation.readATask'),
  draft_start: tr('conversation.planStarted'),
  plan_edit: tr('conversation.planEdited'),
  plan_show: null,
  agreement_edit: tr('conversation.editedTheAgreement'),
  agreement_get: tr('conversation.readTheAgreement'),
  agreement_list: tr('conversation.listedTheAgreements'),
  agreement_review: tr('conversation.reviewedTheAgreement'),
  agreement_start: tr('conversation.agreementStarted'),
  map_approve: tr('conversation.approvedTheMap'),
  map_propose: tr('conversation.proposedAMap'),
  outline: tr('conversation.readTheOutline'),
  plan_approve: tr('conversation.approvedThePlan'),
  roadmap_approve: tr('conversation.approvedTheRoadmap'),
  roadmap_propose: tr('conversation.proposedARoadmap'),
  vision_approve: tr('conversation.approvedTheVision'),
  vision_propose: tr('conversation.proposedAVision'),
  where_is: tr('conversation.foundWhereItIs'),
  who_uses: tr('conversation.foundWhoUsesIt'),
  workspace_get: tr('conversation.readTheWorkspace'),
}

/** How a tool titled `title` reads: a sentence for Shadows' tools, its title
 * for any other, `null` when it adds no line of its own. */
export function toolText(title: string): string | null {
  const name = /^mcp__shadows__(\w+)/.exec(title)?.[1]
  if (name === undefined) return title
  if (!Object.hasOwn(SENTENCES, name)) return tr('conversation.usedShadows', { name })
  return SENTENCES[name] ?? null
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
  { card: AgentNotice | null; recheck: RecheckNotice | null; intake?: IntakeNotice; merged?: BranchNotice; sender: 'Executor' | 'Shadows' } | null {
  if (entry.kind !== 'UserMessage') return null
  if (entry.author.kind === 'Shadows') {
    const intake = readIntakeNotice(entry.card)
    const merged = readBranchNotice(entry.card)
    return { card: null, recheck: readRecheckNotice(entry.card), ...(intake ? { intake } : {}), ...(merged ? { merged } : {}), sender: 'Shadows' }
  }
  if (entry.author.kind !== 'Executor') return null
  return { card: readAgentNotice(entry.card), recheck: null, sender: 'Executor' }
}

/** An entry that adds no line: a tool call whose result is another entry. */
export function silent(entry: ThreadEntry): boolean {
  return entry.kind === 'ToolCall' && toolText(entry.body) === null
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
