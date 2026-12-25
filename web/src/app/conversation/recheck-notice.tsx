// One job: Shadows' recheck card, the done tasks whose checks no longer pass, drawn as an
// activity item that names each task's plan and links to the task's own version.

import { taskLabel } from '@/api/task-label'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { Bell } from 'lucide-react'
import type { RecheckNotice } from '@/api/runs'
import { planQuery } from '@/api/workflows'
import { useMessages } from '@/i18n'
import { activityMessages } from './activity-messages'
import { CheckRow } from '../check-row'
import { useCoreWords } from '../core-words'
import { TaskName } from '../task-name'

/** A recheck covers every plan of the project, so each failure says which plan it belongs to; until
 * the plan is read, or if it cannot be, the version alone. */
function PlanName({ workflowId, version }: { workflowId: string; version: number }) {
  const say = useMessages(activityMessages)
  const plan = useQuery(planQuery(workflowId))
  return <p className="text-muted-foreground">
    {plan.data !== undefined && <><span dir="auto" className="text-secondary-foreground">{plan.data.title}</span>, </>}
    {say('versionOf', { version })}
  </p>
}

export function RecheckNoticeItem({ recheck, projectId, body = '' }: { recheck: RecheckNotice; projectId: string; body?: string }) {
  const say = useMessages(activityMessages)
  const core = useCoreWords()
  // An empty failed list does not say that every check passed: some may have proved nothing. Only Core's own
  // sentence, the entry body, tells which.
  if (recheck.failed.length === 0) {
    return <section aria-label={say('recheckLabel')} className="surface-panel space-y-2 rounded-xl p-3 text-xs">
      <p className="flex items-center gap-2.5 font-medium text-foreground">
        <Bell aria-hidden className="size-3.5 shrink-0 text-accent-line/85" />
        {say('recheckNoneFailed')}
      </p>
      {body !== '' && <p dir="auto" className="whitespace-pre-wrap text-secondary-foreground">{core.recheck(body)}</p>}
    </section>
  }
  return <section aria-label={say('recheckLabel')} className="surface-panel space-y-2.5 rounded-xl p-3 text-xs">
    <p className="flex items-center gap-2.5 font-medium text-foreground">
      <Bell aria-hidden className="size-3.5 shrink-0 text-accent-line/85" />
      {say('recheckAfter', { task: taskLabel(recheck.cause_task), version: recheck.cause_version })}
    </p>
    <div className="space-y-2 border-t border-border/60 pt-2.5">
      <p className="text-muted-foreground">{say('noLongerPass')}</p>
      <ul className="space-y-2">
        {recheck.failed.map(failure => <li key={failure.attempt_id} className="space-y-1.5">
          <PlanName workflowId={failure.workflow_id} version={failure.version} />
          <Link to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task"
            params={{ projectId, workflowId: failure.workflow_id, version: String(failure.version), task: String(failure.task) }}
            className="font-medium text-accent-line underline underline-offset-2">
            <TaskName task={failure.task} title={failure.title} />
          </Link>
          <ul className="space-y-2">
            {failure.checks.map(check => <CheckRow key={`${check.for_task}:${check.id}`} check={check} reported={false} />)}
          </ul>
        </li>)}
      </ul>
      <p className="text-muted-foreground">{say('doneMarksStand')}</p>
    </div>
  </section>
}
