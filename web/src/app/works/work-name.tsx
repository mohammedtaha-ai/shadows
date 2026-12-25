// One job: what a work is called: the task it carries out, or its conversation's title.

import { useQuery } from '@tanstack/react-query'
import { threadQuery } from '@/api/threads'
import { planQuery } from '@/api/workflows'
import { type Work, worksQuery } from '@/api/works'
import { useMessages } from '@/i18n'
import { TaskName } from '../task-name'
import { stateMessages } from './state-messages'

/** A permission names what it is for without there being a work yet. */
type Named = Pick<Work, 'owner'> & { number?: number }

/** Its number in the project stands in for a title that is not read, so no work is ever nameless. */
export function WorkName({ work, clip }: { work: Named; clip?: boolean }) {
  const t = useMessages(stateMessages)
  const { owner } = work
  const plan = useQuery({ ...planQuery(owner.kind === 'task' ? owner.workflow_id : ''), enabled: owner.kind === 'task' })
  const thread = useQuery({ ...threadQuery(owner.kind === 'thread' ? owner.thread_id : ''), enabled: owner.kind === 'thread' })
  const number = work.number === undefined ? '' : t('work', { n: work.number })
  if (owner.kind === 'thread') return <bdi className={clip ? 'min-w-0 truncate' : undefined}>{thread.data?.title ?? number}</bdi>
  const title = plan.data?.tasks.find(task => task.number === owner.task)?.title
  return <TaskName task={owner.task} title={title ?? number} clip={clip} />
}

/** A work that another answer names by its id. */
export function NamedWork({ projectId, id }: { projectId: string; id: string }) {
  const works = useQuery(worksQuery(projectId))
  const work = works.data?.find(entry => entry.id === id)
  return work === undefined ? <bdi dir="ltr" className="font-mono">{id.slice(0, 8)}</bdi> : <WorkName work={work} />
}
