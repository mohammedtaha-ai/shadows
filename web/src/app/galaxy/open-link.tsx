// One job: the way from a node to the page that owns it.

import { Link } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import type { GalaxyNode } from '@/api/galaxy'
import { useMessages } from '@/i18n'
import { galaxyMessages } from './messages'

/** Nothing for a kind that has no page yet. */
export function OpenLink({ projectId, node, className, children }: {
  projectId: string; node: GalaxyNode; className?: string; children: ReactNode
}) {
  const t = useMessages(galaxyMessages)
  const { part_id, outcome_id, workflow_id, version, task, element_id } = node.ref
  const shared = { className, 'aria-label': t('open', { title: node.title }) }
  const params = { projectId }
  if (node.kind === 'project') {
    return <Link {...shared} to="/projects/$projectId/state" params={params}>{children}</Link>
  }
  if (node.kind === 'part' && part_id) {
    return <Link {...shared} to="/projects/$projectId/workspace" params={params} search={{ view: 'map', part: part_id }}>{children}</Link>
  }
  if (node.kind === 'outcome' && outcome_id) {
    return <Link {...shared} to="/projects/$projectId/workspace" params={params} search={{ view: 'roadmap', outcome: outcome_id }}>{children}</Link>
  }
  if (node.kind === 'task' && workflow_id && version != null && task != null) {
    return <Link {...shared} to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task"
      params={{ projectId, workflowId: workflow_id, version: String(version), task: String(task) }}>{children}</Link>
  }
  if (node.kind === 'plan' && workflow_id) {
    return <Link {...shared} to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: workflow_id }}>{children}</Link>
  }
  if ((node.kind === 'screen' || node.kind === 'table') && element_id) {
    return <Link {...shared} to="/projects/$projectId/state" params={params}
      search={{ view: node.kind === 'screen' ? 'screens' : 'tables', element: element_id }}>{children}</Link>
  }
  if (node.kind === 'flow' || node.kind === 'technology') {
    return <Link {...shared} to="/projects/$projectId/workspace" params={params} search={{ view: 'analysis' }}>{children}</Link>
  }
  return null
}
