// One job: the project's work beside a session that has not started.

import { useNavigate } from '@tanstack/react-router'
import { useState } from 'react'
import type { MockupSelection } from '@/api/mockups'
import type { ProjectExecution } from '@/api/runs'
import { MockupBrowser } from '../mockup-browser'
import { ConversationDock, type ConversationDockState } from './conversation-dock'
import { DockExecutors } from './dock-executors'
import { DockPlans } from './dock-plans'

/** A plan opens on its own page: no conversation is here yet to point its tasks at. */
export function DraftDock({ projectId, state, onStateChange, containerWidth, narrow, mockupsOnly, onClose }: {
  projectId: string
  state: ConversationDockState
  onStateChange: (next: ConversationDockState) => void
  containerWidth: number | null
  narrow: boolean
  mockupsOnly: boolean
  onClose: () => void
}) {
  const navigate = useNavigate()
  const [execution, setExecution] = useState<ProjectExecution | null>(null)
  const [mockup, setMockup] = useState<MockupSelection | null>(null)
  return (
    <ConversationDock state={state} onStateChange={onStateChange} containerWidth={containerWidth}
      narrow={narrow} mockupsOnly={mockupsOnly} suspended={false} onClose={onClose}>
      {() => {
        if (state.active === 'executors') {
          return <DockExecutors projectId={projectId} selected={execution} onSelectAttempt={setExecution} />
        }
        if (state.active === 'mockups') {
          return <MockupBrowser projectId={projectId} selection={mockup} onSelect={setMockup} />
        }
        return <DockPlans projectId={projectId} onOpenPlan={({ workflowId }) => {
          void navigate({ to: '/projects/$projectId/workflows/$workflowId', params: { projectId, workflowId } })
        }} />
      }}
    </ConversationDock>
  )
}
