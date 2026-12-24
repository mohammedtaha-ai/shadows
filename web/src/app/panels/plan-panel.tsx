// One job: the project's plans in the side panel, and the one that is open.
import type { Viewport } from '@xyflow/react'
import { useNavigate } from '@tanstack/react-router'
import type { PanelProps } from './panel'
import { usePanels } from './panels-context'
import { PlanList } from './plan-list'
import { PlanSidePanel, type SideShown } from './plan-side-panel'

// Where each plan was left on its canvas, while the app is open.
const viewports = new Map<string, Viewport>()

export function PlanPanel({ context, state: shown, onState }: PanelProps<SideShown>) {
  const { conversation, narrow, toggle } = usePanels()
  const navigate = useNavigate()
  const { projectId } = context
  if (shown === undefined) return <PlanList projectId={projectId} onOpenPlan={onState} />
  const place = `${context.threadId ?? projectId}:${shown.workflowId}`
  return (
    <PlanSidePanel key={place} shown={shown} projectId={projectId} onClose={() => onState(undefined)}
      initialViewport={shown.taskNumber === null ? viewports.get(place) : undefined}
      onViewportChange={viewport => { viewports.set(place, viewport) }}
      onPointAt={(plan, task) => {
        if (conversation.current === null) {
          void navigate({ to: '/projects/$projectId/workflows/$workflowId', params: { projectId, workflowId: plan.id }, search: { task: task.number, selected: task.number } })
          return
        }
        conversation.current.pointAt(plan, task)
        // The conversation takes the focus itself, so the panel only steps aside.
        if (narrow) toggle()
      }} />
  )
}
