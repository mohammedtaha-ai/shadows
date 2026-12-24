// One job: the Designer's mockups in the side panel.
import { useQuery } from '@tanstack/react-query'
import type { MockupSelection } from '@/api/mockups'
import { threadsQuery } from '@/api/threads'
import { MockupBrowser } from '../mockup-browser'
import type { PanelProps } from './panel'

export function MockupsPanel({ context: { projectId, threadId, thread }, state, onState }: PanelProps<MockupSelection>) {
  const parentId = thread?.design_parent_thread_id
  const parent = useQuery(threadsQuery(projectId)).data?.find(item => item.id === parentId)
  return <MockupBrowser projectId={projectId} designThreadId={thread?.agent_role === 'ui_ux' ? threadId : undefined}
    selection={state ?? null} onSelect={onState} parentId={parent?.id} />
}
