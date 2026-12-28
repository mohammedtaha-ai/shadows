// One job: everything alive around the open conversation, or project, in folded sections.
import type { PanelProps } from '../panel'
import { ChangesSection } from './changes-section'
import { ConnectorsSection } from './connectors-section'
import { EnvironmentSection } from './environment-section'
import { OutputsSection } from './outputs-section'
import type { Folds } from './section'
import { TasksSection } from './tasks-section'

export function ActivityPanel({ context: { projectId, project, threadId }, state, onState }: PanelProps<{ open: Record<string, boolean> }>) {
  const chosen = state?.open ?? {}
  const folds: Folds = { chosen, choose: (id, open) => onState({ open: { ...chosen, [id]: open } }) }
  return (
    <div className="min-h-0 flex-1 space-y-2.5 overflow-y-auto p-3">
      {project.directory != null && <EnvironmentSection projectId={projectId} folds={folds} />}
      <ConnectorsSection project={project} folds={folds} />
      <OutputsSection projectId={projectId} threadId={threadId} folds={folds} />
      <ChangesSection projectId={projectId} folds={folds} />
      <TasksSection projectId={projectId} threadId={threadId} folds={folds} />
    </div>
  )
}
