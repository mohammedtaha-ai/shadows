// One job: each thing a day holds as a row that says how it stands and opens where it is dealt with.
import { Link } from '@tanstack/react-router'
import { cn } from 'cn'
import { ChevronRight } from 'lucide-react'
import { Children, Fragment, type ReactNode } from 'react'
import { wroteOutside } from '@/api/runs'
import type { StandingPlace, StandingStopped, StandingUnsettled, StandingWaiting, StandingWorking } from '@/api/standing'
import { taskLabel } from '@/api/task-label'
import { Ltr, useMessages } from '@/i18n'
import { turnStopMessages } from '../conversation/turn-stop-messages'
import { homeMessages } from '../home-messages'
import { ATTEMPT_LOOK, type Look, TASK_STATE_LOOK, TONE_CLASS, useAttemptWord } from '../task-state'
import { LookIcon } from '../task-state-mark'
import { WroteOutsideBrief } from '../works/wrote-outside-brief'
import { useAgo } from './ago'
import { type FinishedRun, type Placed, projectName, rowId } from './feed'
import { PermissionChoice } from './permission-choice'
import { placeOf } from './place'
import { leaveBy } from './row-return'
import { rowClass } from './section'
import { QUIET_LOOK, stoppedLook, unsettledLook, useStandingWords, waitingLook } from './standing-words'

/** The task's label, the title and what stands under it are apart, so each takes its own direction. */
export function Row({ projectId, kind, at, look, title, said, more, under }: {
  projectId: string
  /** What the row is of; with its place it is the row's own name. */
  kind: string
  at: StandingPlace
  look: Look
  title: string
  /** The line under the title. */
  said: ReactNode
  /** A line of its own under that. */
  more?: ReactNode
  /** Under the link, and no part of it. */
  under?: ReactNode
}) {
  const id = rowId(kind, at)
  return (
    <li>
      <Link {...placeOf(projectId, kind, at)} data-row={id} onClick={() => leaveBy(id)} className={cn(rowClass, 'items-start')}>
        <LookIcon look={look} className="mt-0.5 size-4" />
        <span className="min-w-0 flex-1 space-y-0.5">
          <span className="flex gap-1.5 text-sm">
            {at.task !== null && <span className="shrink-0 text-muted-foreground"><Ltr>{taskLabel(at.task)}</Ltr></span>}
            <bdi dir="auto" className="block w-fit max-w-full min-w-0 font-medium wrap-anywhere">{title}</bdi>
          </span>
          <span className="block text-xs text-muted-foreground">{said}</span>
          {more}
        </span>
        <ChevronRight aria-hidden className="mt-0.5 size-4 shrink-0 text-faint-foreground rtl:-scale-x-100" />
      </Link>
      {under}
    </li>
  )
}

/** Its parts with a point between them; what is not there is left out. */
export function Said({ children }: { children: ReactNode }) {
  return Children.toArray(children).map((part, index) => <Fragment key={index}>{index > 0 && ' · '}{part}</Fragment>)
}

/** `named` adds the project, where rows of several stand together. */
interface RowOf<T> { of: Placed<T>; named?: boolean }

export function WaitingRow({ of: { project, item }, named = false }: RowOf<StandingWaiting>) {
  const words = useStandingWords()
  const ago = useAgo()
  const waits = words.waits(item)
  const asks = item.kind === 'permission' || item.kind === 'question'
  // Some proposals carry no words of their own; what they are is their title then.
  const bare = item.title === ''
  return <Row projectId={project.project_id} kind={item.kind} at={item.at} look={waitingLook(item.kind)} title={bare ? waits : item.title}
    said={<Said>
      {asks ? <span><bdi>{words.agent(item.agent)}</bdi> {waits}</span> : !bare && waits}
      {item.kind === 'message' && <bdi>{words.agent(item.agent)}</bdi>}
      {named && <bdi>{projectName(project)}</bdi>}
      <bdi>{ago(item.since * 1000)}</bdi>
    </Said>}
    more={<WroteOutsideBrief paths={wroteOutside(item)} />}
    under={item.kind === 'permission' && <PermissionChoice at={item.at} title={item.title} />} />
}

export function StoppedRow({ of: { project, item }, named = false }: RowOf<StandingStopped>) {
  const stop = useMessages(turnStopMessages)
  const words = useStandingWords()
  const ago = useAgo()
  const look = stoppedLook(item.cause)
  return <Row projectId={project.project_id} kind="stopped" at={item.at} look={look} title={item.title}
    said={<Said>
      <span className={TONE_CLASS[look.tone].text}>{words.cause(item)}</span>
      <bdi>{words.agent(item.agent)}</bdi>
      {named && <bdi>{projectName(project)}</bdi>}
      <bdi>{ago(item.ended_at * 1000)}</bdi>
    </Said>}
    more={<WroteOutsideBrief paths={wroteOutside(item)} />}
    under={item.reason !== null && item.reason !== '' && (
      <details className="px-4 pb-3 ps-11 text-xs text-muted-foreground">
        <summary className="w-fit cursor-pointer rounded-sm outline-none focus-visible:ring-2 focus-visible:ring-ring">{stop('original')}</summary>
        <p dir="ltr" className="mt-1 text-start font-mono break-words whitespace-pre-wrap">{item.reason}</p>
      </details>
    )} />
}

export function WorkingRow({ of: { project, item }, named = false }: RowOf<StandingWorking>) {
  const t = useMessages(homeMessages)
  const words = useStandingWords()
  const ago = useAgo()
  return <Row projectId={project.project_id} kind="working" at={item.at} look={item.quiet ? QUIET_LOOK : TASK_STATE_LOOK.working} title={item.title}
    said={<Said>
      {item.quiet && <span className={TONE_CLASS[QUIET_LOOK.tone].text}>{words.quiet(item.last_sign_at)}</span>}
      <bdi>{words.agent(item.agent)}</bdi>
      {named && <bdi>{projectName(project)}</bdi>}
      <bdi>{t('started', { ago: ago(item.started_at * 1000) })}</bdi>
      {item.queued > 0 && t('queued', { n: item.queued })}
    </Said>}
    more={item.doing !== null && item.doing !== '' && (
      <span className="flex gap-1 text-xs text-muted-foreground">
        <span className="shrink-0">{t(item.quiet ? 'wasDoing' : 'doing')}</span>
        <bdi dir="auto" title={item.doing} className="block w-fit min-w-0 truncate">{item.doing}</bdi>
      </span>
    )} />
}

export function UnsettledRow({ of: { project, item }, named = false }: RowOf<StandingUnsettled>) {
  const words = useStandingWords()
  const ago = useAgo()
  const look = unsettledLook(item.kind)
  return <Row projectId={project.project_id} kind={item.kind} at={item.at} look={look} title={item.title}
    said={<Said>
      <span className={TONE_CLASS[look.tone].text}>{words.unsettled(item.kind)}</span>
      {item.agent !== null && <bdi>{words.agent(item.agent)}</bdi>}
      {named && <bdi>{projectName(project)}</bdi>}
      <bdi>{ago(item.since * 1000)}</bdi>
    </Said>}
    more={<WroteOutsideBrief paths={wroteOutside(item)} />} />
}

/** An ended run, in the words of its attempt: a commit is a fact, not a success. */
export function FinishedRow({ of: { project, run }, named = false }: { of: FinishedRun; named?: boolean }) {
  const t = useMessages(homeMessages)
  const word = useAttemptWord()
  const ago = useAgo()
  const look = ATTEMPT_LOOK[run.state]
  const at = { thread_id: run.thread_id, group_id: null, workflow_id: run.workflow_id, version: run.version, task: run.task, attempt_id: run.id, work_id: null, request_id: null, item_id: null }
  return <Row projectId={project.id} kind="finished" at={at} look={look} title={run.task_title ?? t('task')}
    said={<Said>
      <span className={TONE_CLASS[look.tone].text}>{word(run.state)}</span>
      {named && <bdi>{project.name}</bdi>}
      {run.plan_title && <bdi>{run.plan_title}</bdi>}
      <Ltr>{run.model}</Ltr>
      <bdi>{ago(run.ended_at ?? run.started_at)}</bdi>
    </Said>} />
}
