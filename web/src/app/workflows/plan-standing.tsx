// One job: how an approved plan stands in one line of words, the worst first, each word opening its tasks.

import { Link } from '@tanstack/react-router'
import { cn } from 'cn'
import { ChevronDown } from 'lucide-react'
import type { Plan, PlanTask } from '@/api/workflows'
import {
  DropdownMenu, DropdownMenuContent, DropdownMenuGroup, DropdownMenuItem, DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { useMessages } from '@/i18n'
import { TaskName } from '../task-name'
import { TASK_STATE_LOOK, TONE_CLASS, type TaskState, useTaskStateWord } from '../task-state'
import { TaskStateIcon } from '../task-state-mark'
import { workflowsMessages } from './messages'
import type { TaskStates } from './phase-layout'

/** What went wrong, then what waits for the person, then what goes on by itself. */
const RANK: Record<TaskState, number> = {
  failed: 0, check_failed: 1, interrupted: 2, stopped: 3, handed_back: 4, done_unpassed: 5, unreadable: 6,
  waits_for_review: 7, working: 8, begun: 9, not_started: 10, unread: 11,
  done_unproved: 12, done_partly: 13, done: 14,
}

const ENTRY = 'inline-flex items-center gap-1 rounded outline-none underline-offset-2 hover:underline focus-visible:ring-2 focus-visible:ring-ring'

/** Draws nothing for a draft, nor while no task's progress is known: the progress block says why. */
export function PlanStanding({ plan, projectId, states }: { plan: Plan; projectId: string; states: TaskStates | undefined }) {
  const t = useMessages(workflowsMessages)
  const word = useTaskStateWord()
  const groups = new Map<TaskState, PlanTask[]>()
  for (const task of plan.tasks) {
    const state = states?.get(task.number)
    if (state !== undefined) groups.set(state, [...(groups.get(state) ?? []), task])
  }
  if ([...groups.keys()].every((state) => state === 'unread' || state === 'unreadable')) return null

  const page = (task: PlanTask) => <Link to="/projects/$projectId/workflows/$workflowId"
    params={{ projectId, workflowId: plan.id }} search={{ task: task.number, selected: task.number }} />
  return (
    <div data-plan-standing role="group" aria-label={t('standingLabel')} className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs font-medium">
      {[...groups].sort(([a], [b]) => RANK[a] - RANK[b]).map(([state, tasks]) => {
        const tone = TONE_CLASS[TASK_STATE_LOOK[state].tone].text
        const text = <><TaskStateIcon state={state} />{t('standingCount', { state: word(state), n: tasks.length })}</>
        const [only] = tasks
        if (tasks.length === 1 && only !== undefined) {
          return <Link key={state} to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: plan.id }}
            search={{ task: only.number, selected: only.number }} title={only.title} className={cn(ENTRY, tone)}>{text}</Link>
        }
        return (
          <DropdownMenu key={state}>
            <DropdownMenuTrigger render={<button type="button" className={cn(ENTRY, 'cursor-pointer', tone)} />}>
              {text}<ChevronDown aria-hidden className="size-3" />
            </DropdownMenuTrigger>
            <DropdownMenuContent align="start" className="w-auto max-w-96 shadow-lg">
              <DropdownMenuGroup>
                {tasks.map((task) => <DropdownMenuItem key={task.id} render={page(task)}>
                  <TaskName task={task.number} title={task.title} clip />
                </DropdownMenuItem>)}
              </DropdownMenuGroup>
            </DropdownMenuContent>
          </DropdownMenu>
        )
      })}
    </div>
  )
}
