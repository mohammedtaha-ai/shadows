// One job: the plan version a conversation's entry refers to, with the card that decides on it.

import type { ThreadEntry } from '@/api/threads'

/** The plan version an entry refers to, and the task if it names one. */
export function planRefs(entry: ThreadEntry): { workflowId: string | null; taskId: string | null } {
  let workflowId: string | null = null
  let taskId: string | null = null
  for (const ref of entry.refs) {
    if ('Workflow' in ref) workflowId = ref.Workflow
    if ('Task' in ref) taskId = ref.Task
  }
  return { workflowId, taskId }
}

/** The plan cards that hold the decision: the last one of each version, so it stands in one place. */
export function decidingCards(entries: readonly ThreadEntry[]): ReadonlySet<string> {
  const last = new Map<string, string>()
  for (const entry of entries) {
    const { workflowId } = planRefs(entry)
    if (entry.kind === 'PlanView' && workflowId !== null) last.set(workflowId, entry.id)
  }
  return new Set(last.values())
}
