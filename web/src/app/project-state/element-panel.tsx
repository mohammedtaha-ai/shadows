// One job: one table or screen opened in full: its state, its part, its tasks and its revisions.
import { tr, word } from '@/i18n'
import { taskLabel } from '@/api/task-label'
import { useQuery } from '@tanstack/react-query'
import { X } from 'lucide-react'
import { Link } from '@tanstack/react-router'
import { elementRevisionsQuery, projectStateQuery, type ElementTask, type ElementView } from '@/api/project-state'
import { ElementContent } from '@/app/element-content'
import { ErrorLine } from '@/app/error-line'
import { Button } from '@/components/ui/button'
import { Panel } from '@/components/ui/panel'
import { SkeletonContent } from '@/components/ui/skeleton'
import { StateBadge } from './state-badge'

const link = 'text-accent-line hover:underline'

function TaskLines({ projectId, tasks }: { projectId: string; tasks: ElementTask[] }) {
  if (tasks.length === 0) return <p className="text-muted-foreground">{tr('projectState.noTaskYet')}</p>
  return (
    <ul className="space-y-0.5">
      {tasks.map((task, index) => (
        <li key={`${task.workflow_id}:${task.task}:${index}`} dir="auto">
          <Link to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task"
            params={{ projectId, workflowId: task.workflow_id, version: String(task.version), task: String(task.task) }}
            className={link}>
            {taskLabel(task.task)} · v{task.version} · r{task.revision} · {word(task.action)} · {task.file}
            {task.symbol_id != null ? ` · ${task.symbol_id}` : ''}
            {task.symbol_state != null ? ` (${task.symbol_state})` : ''}
          </Link>
        </li>
      ))}
    </ul>
  )
}

export function ElementPanel({ projectId, view, revision, names, onClose }: {
  projectId: string
  view: ElementView
  revision?: number
  names: (id: string) => string | undefined
  onClose: () => void
}) {
  const { element, state } = view
  const parts = useQuery(projectStateQuery(projectId))
  const revisions = useQuery(elementRevisionsQuery(projectId, element.id))
  const partTitle = parts.data?.parts.find(part => part.part_id === element.part_id)?.title ?? element.part_id
  const all = revisions.data ?? []
  const built = state.built_revision === null ? undefined : all.find(item => item.revision === state.built_revision)
  const latest = all.find(item => item.revision === element.revision)
  return (
    <aside aria-label={tr('projectState.element', { elementId: element.id })}>
      <Panel className="space-y-3 rounded-xl p-4 text-xs">
        <div className="flex items-start gap-2">
          <h2 dir="auto" className="min-w-0 flex-1 text-sm font-semibold">{element.id} · {word(element.content.kind)} · {element.content.name}</h2>
          <Button variant="ghost" size="icon-sm" title={tr('projectState.close')} onClick={onClose}><X aria-hidden /><span className="sr-only">{tr('projectState.close')}</span></Button>
        </div>
        <div className="flex flex-wrap items-center justify-between gap-2">
          <StateBadge state={state.state} />
          {element.content.kind === 'screen' && !element.deleted && <Link className={link}
            to="/projects/$projectId/new" params={{ projectId }}
            search={{ role: 'ui_ux', screen_id: element.id, screen_revision: revision ?? element.revision }}>{tr('projectState.design')}</Link>}
        </div>
        {state.why != null && <p dir="auto" className="text-muted-foreground">{state.why}</p>}
        <p>
          {tr('projectState.partIs')}{' '}
          {element.part_id === null ? tr('projectState.notPlacedOnTheMapYet') : (
            <Link to="/projects/$projectId/state" params={{ projectId }} search={{ view: 'state', part: element.part_id }}
              dir="auto" className={link}>
              {partTitle}
            </Link>
          )}
        </p>
        {element.outcomes.length > 0 && (
          <p className="flex flex-wrap gap-x-2">
            {tr('projectState.outcomes')}
            {element.outcomes.map(id => (
              <Link key={id} to="/projects/$projectId/workspace" params={{ projectId }}
                search={{ view: 'roadmap', outcome: id }} className={link}>
                {id}
              </Link>
            ))}
          </p>
        )}
        {state.confirmed === 'file_and_symbol' && <p>{tr('projectState.fileAndSymbolConfirmed')}</p>}
        {state.confirmed === 'file_only' && <p>{tr('projectState.fileConfirmed')}</p>}
        {element.content.kind === 'screen' && (
          <Link to="/projects/$projectId/state" params={{ projectId }}
            search={{ view: 'mockups', element: element.id }} className={link}>{tr('projectState.screenMockups')}</Link>
        )}
        <div className="space-y-1">
          <h3 className="font-medium">{tr('projectState.builtBy')}</h3>
          <TaskLines projectId={projectId} tasks={state.done} />
        </div>
        <div className="space-y-1">
          <h3 className="font-medium">{tr('projectState.plannedIn')}</h3>
          <TaskLines projectId={projectId} tasks={state.planned} />
        </div>
        <div className="space-y-2">
          <h3 className="font-medium">{tr('projectState.revisions')}</h3>
          {revisions.isPending && <SkeletonContent label={tr('projectState.loadingRevisions')} layout="detail" />}
          {revisions.isError && <ErrorLine error={revisions.error} />}
          {revisions.isSuccess && (
            <>
              {state.behind && built !== undefined && latest !== undefined && (
                <>
                  <section aria-label={tr('projectState.builtRevision')} className="space-y-1 rounded-lg border border-border p-2">
                    <h4 className="font-medium">{tr('projectState.builtR', { revision: built.revision })}</h4>
                    <ElementContent element={built} names={names} />
                  </section>
                  <section aria-label={tr('projectState.plannedChange')} className="space-y-1 rounded-lg border border-border p-2">
                    <h4 className="font-medium">{tr('projectState.plannedChangeR', { revision: latest.revision })}</h4>
                    <ElementContent element={latest} names={names} />
                  </section>
                </>
              )}
              {all.map(item => (
                <details key={item.revision} open={item.revision === revision}
                  className="rounded-lg border border-border p-2">
                  <summary className="cursor-pointer">
                    r{item.revision} · {item.created_at}{item.deleted ? ` · ${tr('projectState.wasDeleted')}` : ''}
                  </summary>
                  <div className="mt-2"><ElementContent element={item} names={names} /></div>
                </details>
              ))}
            </>
          )}
        </div>
      </Panel>
    </aside>
  )
}
