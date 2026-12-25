// One job: where a task's agent wrote or writes, and where it writes from the next start.

import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { useRef, useState } from 'react'
import { harnessesQuery } from '@/api/harnesses'
import type { TaskRun } from '@/api/runs'
import { type DirectGrant, placeOf, workModesQuery } from '@/api/work-modes'
import type { WorkOwner } from '@/api/works'
import { useMessages } from '@/i18n'
import { ReadLine } from '../read-line'
import { GrantDialog } from './grant-dialog'
import { WhereLine } from './where-line'
import { whereMessages } from './where-messages'

const linkClass = 'rounded-sm underline underline-offset-2 outline-none hover:no-underline focus-visible:ring-2 focus-visible:ring-ring'

export function TaskWhere({ projectId, owner, run, writes, review = true }: {
  projectId: string
  owner: Extract<WorkOwner, { kind: 'task' }>
  run: Pick<TaskRun, 'latest' | 'executor' | 'start' | 'done'>
  writes: readonly string[]
  /** Not where the page already leads to the work's review. */
  review?: boolean
}) {
  const t = useMessages(whereMessages)
  const home = useRef<HTMLDivElement>(null)
  const [asking, setAsking] = useState(false)
  const [given, setGiven] = useState(false)
  const modes = useQuery(workModesQuery(projectId))
  const harnesses = useQuery(harnessesQuery)
  const { latest, executor, start, done } = run
  const place = latest === null ? {} : placeOf(latest)
  const running = latest?.state === 'running'
  // A start that waits on something is still ahead of it, and the place may be what the person changes first.
  const ahead = !running && !done && (start.allowed || start.code === 'saved_clash')
  const kind = executor?.harness ?? latest?.harness
  const agent = harnesses.data?.find(item => item.kind === kind)?.label ?? kind
  const grant = modes.data?.direct.find(entry => isFor(entry, owner)) ?? null
  const next = modes.data?.roles.find(role => role.role === 'executor')?.in_force ?? modes.data?.in_force
  if (place.mode === undefined && !ahead) return null
  return (
    <div ref={home} tabIndex={-1} className="mt-2 space-y-1 rounded-sm outline-none focus-visible:ring-2 focus-visible:ring-ring">
      {place.mode !== undefined && <div>
        <WhereLine projectId={projectId} where={{ mode: place.mode, from: place.mode_from ?? null, grant: running ? grant : null }}>
          {review && place.workspace_id != null && <Link to="/projects/$projectId/works/$workId" params={{ projectId, workId: place.workspace_id }} className={linkClass}>{t('review')}</Link>}
        </WhereLine>
      </div>}
      {ahead && (next === undefined ? <ReadLine read={modes} reading={t('reading')} unread={t('unread')} narrow />
        : <div>
          <WhereLine projectId={projectId} before={t('next')}
            where={grant === null ? { mode: next.mode, from: next.from, stricter: next.stricter_because } : { mode: 'direct', from: 'work', grant }}>
            {grant === null && agent !== undefined && <button type="button" className={linkClass} onClick={() => { setGiven(false); setAsking(true) }}>{t('allow')}</button>}
          </WhereLine>
        </div>)}
      <p role="status" className="text-xs text-muted-foreground empty:hidden">{given && t('given')}</p>
      {agent !== undefined && <GrantDialog projectId={projectId} owner={owner} agent={agent} writes={writes} open={asking} home={home}
        onGiven={() => { setAsking(false); setGiven(true) }} onClose={() => setAsking(false)} />}
    </div>
  )
}

const isFor = (grant: DirectGrant, owner: Extract<WorkOwner, { kind: 'task' }>) => grant.owner.kind === 'task'
  && grant.owner.workflow_id === owner.workflow_id && grant.owner.version === owner.version && grant.owner.task === owner.task
