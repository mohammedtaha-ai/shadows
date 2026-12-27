// One job: the way from a node to what it opens: inside the galaxy, or the page that owns it.

import { tr } from '@/i18n'
import { Link } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import type { GalaxyNode } from '@/api/galaxy'

/** The kinds drawn from inside in the 2D form. */
export const HAS_INSIDE = new Set(['part', 'table', 'screen', 'outcome'])

/** Nothing for a kind that has no page yet. */
export function OpenLink({ projectId, node, className, children, onInside }: {
  projectId: string; node: GalaxyNode; className?: string; children: ReactNode
  /** Goes inside without following the link, so the 3D form can fly there first. */
  onInside?: (id: string) => void
}) {
  const { workflow_id, version, task } = node.ref
  const shared = { className, 'aria-label': tr('galaxy.open2', { node: node.title }) }
  const params = { projectId }
  if (node.kind === 'project') {
    return <Link {...shared} to="/projects/$projectId/state" params={params}>{children}</Link>
  }
  if (HAS_INSIDE.has(node.kind)) {
    return <Link {...shared} to="/projects/$projectId/galaxy" params={params} search={{ view: '2d', in: node.id, node: node.id }}
      onClick={onInside && (event => {
        if (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey) return
        event.preventDefault()
        onInside(node.id)
      })}>{children}</Link>
  }
  if (node.kind === 'task' && workflow_id && version != null && task != null) {
    return <Link {...shared} to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task"
      params={{ projectId, workflowId: workflow_id, version: String(version), task: String(task) }}>{children}</Link>
  }
  if (node.kind === 'plan' && workflow_id) {
    return <Link {...shared} to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: workflow_id }}>{children}</Link>
  }
  if (node.kind === 'flow' || node.kind === 'technology') {
    return <Link {...shared} to="/projects/$projectId/workspace" params={params} search={{ view: 'analysis' }}>{children}</Link>
  }
  return null
}
