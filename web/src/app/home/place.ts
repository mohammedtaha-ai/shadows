// One job: the exact address where a thing that stands somewhere is answered or read.
import { linkOptions } from '@tanstack/react-router'
import type { StandingPlace } from '@/api/standing'
import { isProposal } from './feed'

/** What a link and `navigate` both take. `kind` is the kind of the thing, where it has one. */
export function placeOf(projectId: string, kind: string, at: StandingPlace) {
  // A proposal or a decision is answered on the project's page of them, whatever conversation it came from.
  if (isProposal(kind) && at.item_id !== null) return linkOptions({ to: '/projects/$projectId/waiting', params: { projectId }, hash: at.item_id })
  // A finished work is accepted, sent back or rejected where its files are read.
  if (kind === 'result' && at.work_id != null) return linkOptions({ to: '/projects/$projectId/works/$workId', params: { projectId, workId: at.work_id } })
  if (kind === 'decision_accepted') return linkOptions({ to: '/projects/$projectId/workspace', params: { projectId }, search: { view: 'decisions' } })
  if (at.workflow_id !== null && at.version !== null && at.task !== null) {
    return linkOptions({
      to: '/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task',
      params: { projectId, workflowId: at.workflow_id, version: String(at.version), task: String(at.task) },
      hash: at.attempt_id === null ? undefined : `attempt-${at.attempt_id}`,
    })
  }
  if (at.workflow_id !== null) return linkOptions({ to: '/projects/$projectId/workflows/$workflowId', params: { projectId, workflowId: at.workflow_id } })
  const hash = at.request_id === null ? undefined : `permission-${at.request_id}`
  // A group member's conversation has no page a person writes in: it is answered on the group's.
  if (at.group_id !== null) return linkOptions({ to: '/aylul/groups/$groupId', params: { groupId: at.group_id }, hash })
  if (at.thread_id !== null) return linkOptions({ to: '/projects/$projectId/threads/$threadId', params: { projectId, threadId: at.thread_id }, hash })
  return linkOptions({ to: '/projects/$projectId', params: { projectId } })
}
