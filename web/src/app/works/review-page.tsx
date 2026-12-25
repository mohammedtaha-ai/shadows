// One job: one work's page: whether its result may come into the person's files, and everything that speaks to it.

import { useQuery } from '@tanstack/react-query'
import { getRouteApi, Link } from '@tanstack/react-router'
import { type Work, workChangesQuery, workQuery } from '@/api/works'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useMessages } from '@/i18n'
import { DoneLine } from '../done-line'
import { ReadLine } from '../read-line'
import { AcceptedOverNote } from './accepted-over'
import { BothVersions } from './both-versions'
import { passedForNothing } from './evidence'
import { Findings } from './findings'
import { HeldNotice } from './held-notice'
import { LaterTry } from './later-try'
import { MadeReadyNote } from './made-ready'
import { offeredOf } from './offered'
import { reviewMessages } from './review-messages'
import { useProofs } from './use-proofs'
import { useStricterNow } from './use-stricter-now'
import { hasResult, verdictOf } from './verdict'
import { WhereLine } from './where-line'
import { WorkActions } from './work-actions'
import { WorkFiles } from './work-files'
import { WorkName } from './work-name'
import { WorkStateMark } from './work-state-mark'

const route = getRouteApi('/projects/$projectId/works/$workId')
const linkClass = 'rounded-sm underline underline-offset-2 outline-none hover:no-underline focus-visible:ring-2 focus-visible:ring-ring'

export function ReviewPage() {
  const t = useMessages(reviewMessages)
  const { projectId, workId } = route.useParams()
  const read = useQuery(workQuery(workId))
  return (
    <div className="flex-1 overflow-y-auto">
      <div className="mx-auto max-w-4xl space-y-5 px-4 py-5 sm:px-8 sm:py-6">
        <Link to="/projects/$projectId/works" params={{ projectId }}
          className="rounded-sm text-xs text-muted-foreground outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring">{t('back')}</Link>
        {read.isPending ? <SkeletonContent label={t('reading')} layout="detail" /> : <ReadLine read={read} unread={t('unread')} />}
        {read.data !== undefined && <Review key={read.data.id} work={read.data} />}
      </div>
    </div>
  )
}

function Review({ work }: { work: Work }) {
  const t = useMessages(reviewMessages)
  const changes = useQuery({ ...workChangesQuery(work.id, work.state === 'open'), enabled: work.state !== 'opening' && work.state !== 'deleted' })
  const record = useProofs(work, changes.data)
  const { attempt, run, came } = record
  const stricter = useStricterNow(work, attempt?.mode, attempt?.mode_from)
  // Its task's done mark sends a result on, so until then a finished one still stands as open.
  const yours = work.state === 'open' && work.taken_over_at !== null
  const open = work.state === 'opening' || yours || (work.state === 'open' && !hasResult(came))
  const verdict = verdictOf(work, record.proofs, came)
  const { owner, project_id: projectId } = work
  return (
    <>
      <header className="space-y-2">
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
          <h1 className="min-w-0 text-xl font-semibold tracking-tight"><WorkName work={work} /></h1>
          <WorkStateMark work={work} ended={hasResult(came) ? 'finished' : came === 'stopped' ? 'stopped' : undefined} />
        </div>
        <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-muted-foreground">
          {/* A work exists only where an agent has files of its own. */}
          <WhereLine projectId={projectId} folder={work.folder} where={{ mode: attempt?.mode ?? 'isolated', from: attempt?.mode_from ?? null, stricter }} />
          {run !== undefined && (run.done ? <DoneLine run={run} brief /> : <span>{t('notJudged')}</span>)}
          {owner.kind === 'task'
            ? <Link to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task" className={linkClass}
              params={{ projectId, workflowId: owner.workflow_id, version: String(owner.version), task: String(owner.task) }}>{t('toTask')}</Link>
            : <Link to="/projects/$projectId/threads/$threadId" className={linkClass} params={{ projectId, threadId: owner.thread_id }}>{t('toThread')}</Link>}
        </div>
      </header>
      <p aria-live="polite" className="text-lg leading-snug font-medium">{t(`verdict_${verdict}`)}</p>
      {!yours && work.state === 'open' && came === 'stands' && attempt?.commit != null && <LaterTry commit={attempt.commit} changes={changes.data} />}
      {work.accepted_over != null && <AcceptedOverNote over={work.accepted_over} />}
      {work.made_ready !== null && <MadeReadyNote made={work.made_ready} prefix={work.prefix} notTaken={work.state === 'deleted' ? [] : changes.data?.not_kept ?? []} />}
      {work.brought_in != null && (work.state === 'open' || work.state === 'ready') && <BothVersions brought={work.brought_in} prefix={work.prefix} yours={yours} />}
      {/* The verdict says all there is to say of checks that run. */}
      {work.reason !== null && work.reason.kind !== 'checking' && <HeldNotice work={work} reason={work.reason} />}
      <WorkActions work={work} checked={record.checked} verdict={verdict} hollow={passedForNothing(record.claims)} came={came} newest={run?.latest ?? null} done={run?.done === true} byRules={attempt?.mode === 'autonomous'} />
      {work.state !== 'deleted' && <>
        {record.reads.length > 0 && <ReadLine read={record.reads} />}
        {owner.kind === 'thread' && <p className="text-sm text-muted-foreground">{t('noTask')}</p>}
        {/* While its agent works there is no result to weigh. Half of what was read would put proven lines above one that failed. */}
        {open ? null : record.proofs === 'reading' ? <SkeletonContent label={t('verdict_reading')} />
          : <Findings record={record} task={owner.kind === 'task' ? owner.task : null} prefix={work.prefix} />}
        <WorkFiles work={work} read={changes} outside={record.outside}
          noting={{ offered: offeredOf(work, came, run?.done === true).includes('sendBack'), result: work.result ?? attempt?.commit ?? null }} />
      </>}
    </>
  )
}
