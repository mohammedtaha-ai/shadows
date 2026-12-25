// One job: a task named by its number and its title.

import { taskLabel } from '@/api/task-label'

/** Each part keeps its own direction: a line that begins with `T1` would otherwise read left to right,
 * and turn an Arabic title around with it. `clip` keeps it on one line and cuts the title at its own end. */
export function TaskName({ task, title, clip = false }: { task: number; title: string; clip?: boolean }) {
  const number = <bdi className="shrink-0">{taskLabel(task)}</bdi>
  if (!clip) return <>{number} · <bdi>{title}</bdi></>
  return <span className="flex min-w-0 gap-1">{number}{' · '}<bdi title={title} className="min-w-0 truncate">{title}</bdi></span>
}
