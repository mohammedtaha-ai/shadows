// One job: the copy of an executor's contract conflict inside the Planner's notice: who decides, with the way to say something about it.

import { taskLabel } from '@/api/task-label'
import { Link } from '@tanstack/react-router'
import type { TaskConflict } from '@/api/runs'
import { Button } from '@/components/ui/button'
import { Ltr, useMessages } from '@/i18n'
import { activityMessages } from './activity-messages'
import { offerToComposer } from './composer-inbox'

/** What the executor reported when the notice was made, linked to the attempt's Report where the current state lives. */
export function ConflictNotice({ conflict, attemptId, answerable }: {
  conflict: TaskConflict
  attemptId: string
  /** The page has this conversation's message box. */
  answerable: boolean
}) {
  const say = useMessages(activityMessages)
  const task = taskLabel(conflict.task)
  return (
    <section aria-label={say('conflictNotice')} className="space-y-1 text-xs">
      <p className="font-medium text-warning">{say('conflictOn', { task })}</p>
      <p><span className="font-medium">{say('expected')}</span> <span dir="auto" className="whitespace-pre-wrap break-words">{conflict.expected}</span></p>
      <p><span className="font-medium">{say('observed')}</span> <span dir="auto" className="whitespace-pre-wrap break-words">{conflict.observed}</span></p>
      <ul className="list-disc ps-5 text-muted-foreground">
        {conflict.evidence.map((e, i) => (
          <li key={i}>
            <span className="font-mono"><Ltr>{e.line === null ? e.path : `${e.path}:${e.line}`}</Ltr></span>{' '}
            <span dir="auto" className="whitespace-pre-wrap break-words">{e.summary}</span>
          </li>
        ))}
      </ul>
      <Link
        to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task"
        params={{
          projectId: conflict.project_id, workflowId: conflict.workflow_id,
          version: String(conflict.version), task: String(conflict.task),
        }}
        hash={`attempt-${attemptId}`}
        className="text-accent-line underline underline-offset-2"
      >
        {say('openReport')}
      </Link>
      <p className="pt-1 text-muted-foreground">{say('conflictDecider')}</p>
      {answerable && <Button type="button" size="sm" variant="outline"
        onClick={() => offerToComposer({ text: say('conflictAbout', { task, version: conflict.version }), images: [] })}>
        {say('conflictAnswer')}
      </Button>}
    </section>
  )
}
