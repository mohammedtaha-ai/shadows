// One job: what stands between a project and its goal, the worst first, as Core gave it.
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { CircleAlert, CircleCheck, CircleDashed, CircleX, RotateCcw } from 'lucide-react'
import { useId } from 'react'
import { type BlockerKind, type BoardBlocker, type BoardCheck, type BoardPart, type BoardTask, type OutcomeStates, type ProjectBoard, projectBoardQuery } from '@/api/project-board'
import type { StandingPart } from '@/api/standing'
import { placeOf, useStandingWords } from '@/app/home'
import { useMoment } from '@/app/moment'
import { proofMessages } from '@/app/proof-messages'
import { ReadLine } from '@/app/read-line'
import { Sentence } from '@/app/sentence'
import type { Look } from '@/app/task-state'
import { LookIcon } from '@/app/task-state-mark'
import { Button } from '@/components/ui/button'
import { Panel } from '@/components/ui/panel'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useMessages } from '@/i18n'
import { boardMessages } from './board-messages'
import { HakimReview } from './hakim-review'

const link = 'text-accent-line hover:underline'

const WRONG: Look = { icon: CircleX, tone: 'bad' }
const WAITS: Look = { icon: CircleAlert, tone: 'attention' }
const AGAIN: Look = { icon: RotateCcw, tone: 'attention' }
const UNPROVED: Look = { icon: CircleDashed, tone: 'attention' }

/** The kinds only the board tells; the others go by the words every list of the project uses for them. */
const OWN = {
  no_longer_holds: ['noLongerHolds', WRONG], done_not_passed: ['doneNotPassed', WRONG], result_not_passed: ['resultNotPassed', WRONG],
  gap: ['gap', WRONG], not_proved: ['notProved', UNPROVED], question: ['question', WAITS], permission: ['permission', WAITS],
  message: ['message', WAITS], stopped: ['stoppedWork', WAITS], needs_recheck: ['needsRecheck', AGAIN],
} as const satisfies Partial<Record<BlockerKind, readonly [keyof typeof boardMessages.en, Look]>>

const isOwn = (kind: BlockerKind): kind is keyof typeof OWN => Object.hasOwn(OWN, kind)

function Worst({ projectId, worst, others }: { projectId: string; worst: BoardBlocker; others: number }) {
  const t = useMessages(boardMessages)
  const words = useStandingWords()
  const { kind, title, at } = worst
  const [key, look] = isOwn(kind) ? OWN[kind] : [null, WAITS] as const
  // A finished work is read and decided on its own page, whatever its checks said.
  const place = kind === 'gap' ? { to: '/projects/$projectId/state' as const, params: { projectId }, search: { view: 'state' as const }, hash: 'gaps' }
    : placeOf(projectId, at.work_id !== null ? 'result' : kind, at)
  return (
    <div data-worst={kind} className="flex items-start gap-2.5">
      <LookIcon look={look} className="mt-1 size-4" />
      <div className="min-w-0 space-y-1">
        <p className="break-words">
          {key !== null ? t(key) : words.waits({ kind: kind as Exclude<BlockerKind, keyof typeof OWN>, held: null })}:{' '}
          <Link {...place} className={`font-medium ${link}`}><bdi>{title}</bdi></Link>
        </p>
        {others > 0 && <p className="text-xs text-muted-foreground"><Sentence text={t('others')} values={{ n: others }} /></p>}
      </div>
    </div>
  )
}

function Unread({ projectId, board, onAgain, asking }: { projectId: string; board: ProjectBoard; onAgain: () => void; asking: boolean }) {
  const t = useMessages(boardMessages)
  const words = useStandingWords()
  const name = (part: BoardPart) => part === 'proofs' ? t('partProofs') : part === 'outcomes' ? t('partOutcomes') : words.part(part as StandingPart)
  return (
    <div className="flex items-start gap-2.5 rounded-xl border border-warning/40 bg-warning/10 p-3 text-sm">
      <LookIcon look={WAITS} className="mt-0.5 size-4" />
      <div className="min-w-0 flex-1 space-y-1">
        <p title={board.unread.map(one => one.reason).join('\n')}>{t('unread', { parts: board.unread.map(one => name(one.part)).join(t('comma')) })}</p>
        {board.tasks_unread > 0 && <p className="text-xs text-muted-foreground"><Sentence text={t('tasksUnread')} values={{ n: board.tasks_unread }} /></p>}
        {board.unread_tasks.length > 0 && <ul className="space-y-0.5 text-xs">
          {board.unread_tasks.map(task => <li key={`${task.at.workflow_id}-${task.at.task}`} className="break-words">
            <Link {...placeOf(projectId, 'task', task.at)} className={link}><bdi>{task.title}</bdi></Link>
          </li>)}
          {board.tasks_unread > board.unread_tasks.length && <li className="text-muted-foreground">{t('more', { n: board.tasks_unread - board.unread_tasks.length })}</li>}
        </ul>}
        <Button variant="outline" size="sm" disabled={asking} onClick={onAgain}>{t('again')}</Button>
      </div>
    </div>
  )
}

/** A roadmap with no outcomes has nothing to count. */
const isEmpty = (outcomes: OutcomeStates | null) => outcomes !== null && Object.values(outcomes).every(n => n === 0)

function Outcomes({ outcomes }: { outcomes: OutcomeStates | null }) {
  const t = useMessages(boardMessages)
  const heading = useId()
  const counted = outcomes === null ? [] : [
    ['proven', t('proven'), outcomes.proven], ['done_not_proved', t('doneNotProved'), outcomes.done_not_proved],
    ['at_work', t('atWork'), outcomes.at_work], ['not_begun', t('notBegun'), outcomes.not_begun],
    ...(outcomes.unread > 0 ? [['unread', t('outcomesUnreadCount'), outcomes.unread] as const] : []),
  ] as const
  return (
    <section aria-labelledby={heading} className="space-y-2">
      <h3 id={heading} className="text-sm font-medium">{t('outcomes')}</h3>
      {outcomes === null ? <p className="text-xs text-muted-foreground">{t('outcomesUnread')}</p> : <>
        <dl className="grid grid-cols-2 gap-x-8 gap-y-2 sm:flex sm:flex-wrap">
          {counted.map(([key, word, n]) => (
            <div key={key} data-outcomes={key} className="flex flex-col-reverse">
              <dt className="text-xs text-muted-foreground">{word}</dt>
              <dd className="text-lg font-semibold tabular-nums">{n}</dd>
            </div>
          ))}
        </dl>
        <p className="text-xs text-muted-foreground">{t('provenMeans')}</p>
      </>}
    </section>
  )
}

const BY = {
  person: null, planner: 'byPlanner', external: 'byExternal', shadows: 'byShadows', carried: 'byCarried', unknown: 'byUnknown',
} as const satisfies Record<BoardTask['done_by'], keyof typeof proofMessages.en | null>

const STATE = {
  failed: 'checkFailed', proved_nothing: 'provedNothing', could_not_run: 'couldNotRun', not_checked: 'notChecked',
} as const

const RUN = {
  attempt: 'runAttempt', recheck: 'runRecheck', closing: 'runClosing', combined: 'runCombined',
} as const satisfies Record<BoardCheck['ran'], keyof typeof boardMessages.en>

/** Which run a judgment comes from, and when that ended. */
function JudgedBy({ check }: { check: BoardCheck }) {
  const t = useMessages(boardMessages)
  const moment = useMoment()
  const text = t('judgedBy', { run: t(RUN[check.ran]), at: moment(check.at) })
  return <p className="break-words"><Sentence text={text} values={{ check: check.id }} /></p>
}

/** Why a task is in its list, in one sentence. */
function Why({ task, held }: { task: BoardTask; held: boolean }) {
  const t = useMessages(boardMessages)
  if (held && task.state === 'failed') return t('recheckFailed')
  if (task.state === 'needs_recheck') {
    if (task.why?.kind === 'gone') return t('changedGone')
    if (task.why?.path == null) return t('changedValues')
    return <Sentence text={t(task.why_more > 0 ? 'changedMore' : 'changed')} values={{ path: task.why.path, n: task.why_more }} />
  }
  return Object.hasOwn(STATE, task.state) ? t(STATE[task.state as keyof typeof STATE]) : t('unknownState')
}

function Tasks({ projectId, title, tasks, more, held = false }: {
  projectId: string; title: string; tasks: readonly BoardTask[]; more: number
  /** They were proved once. */
  held?: boolean
}) {
  const t = useMessages(boardMessages)
  const by = useMessages(proofMessages)
  if (tasks.length === 0) return null
  return (
    <section aria-label={title} className="space-y-2">
      <h3 className="text-sm font-medium">{title}</h3>
      <ul className="space-y-2">
        {tasks.map(task => {
          const marked = BY[task.done_by] === undefined ? 'byUnknown' : BY[task.done_by]
          return (
            <li key={`${task.at.workflow_id}-${task.at.task}`} className="flex items-start gap-2 text-xs">
              <LookIcon look={task.state === 'failed' ? WRONG : held ? AGAIN : UNPROVED} className="mt-0.5" />
              <div className="min-w-0 space-y-0.5 text-muted-foreground">
                <p className="break-words"><Link {...placeOf(projectId, 'task', task.at)} className={`text-sm ${link}`}><bdi>{task.title}</bdi></Link></p>
                <p className="break-words"><Why task={task} held={held} />{!held && marked === null && <> {t('byYou')}</>}{marked !== null && <> {by(marked)}.</>}</p>
                {task.check !== null && <JudgedBy check={task.check} />}
                {task.item !== null && <p className="break-words"><Quoted text={t('agreed')} item={task.item} /></p>}
              </div>
            </li>
          )
        })}
      </ul>
      {more > 0 && <p className="text-xs text-muted-foreground">{t('more', { n: more })}</p>}
    </section>
  )
}

/** A line somebody wrote, in its own direction inside the page's words. */
function Quoted({ text, item }: { text: string; item: string }) {
  const [before, after] = text.split('{item}')
  return <>{before}<bdi>{item}</bdi>{after}</>
}

export function BoardView({ projectId }: { projectId: string }) {
  const t = useMessages(boardMessages)
  const heading = useId()
  const read = useQuery(projectBoardQuery(projectId))
  const board = read.data
  const moment = useMoment()
  return (
    <section data-board aria-labelledby={heading}>
      <Panel className="space-y-5 p-4">
        <div className="flex flex-wrap items-baseline justify-between gap-x-3">
          <h2 id={heading} className="text-base font-semibold">{t('heading')}</h2>
          {board !== undefined && <time dateTime={new Date(board.read_at * 1000).toISOString()} className="text-xs text-muted-foreground">
            {t('readAt', { at: moment(board.read_at * 1000) })}
          </time>}
        </div>
        {read.isPending ? <SkeletonContent label={t('loading')} layout="rows" /> : <ReadLine read={read} unread={t('lost')} />}
        {board !== undefined && <>
          {board.unread.length > 0 && <Unread projectId={projectId} board={board} asking={read.isFetching} onAgain={() => { void read.refetch() }} />}
          {board.worst !== null ? <Worst projectId={projectId} worst={board.worst} others={board.others} /> : (
            <p className="flex items-start gap-2.5">
              <LookIcon look={{ icon: board.unread.length > 0 ? CircleDashed : CircleCheck, tone: 'quiet' }} className="mt-1 size-4" />
              {t(board.unread.length > 0 ? 'nothingRead' : isEmpty(board.outcomes) ? 'nothingYet' : 'nothing')}
            </p>
          )}
          {!isEmpty(board.outcomes) && <Outcomes outcomes={board.outcomes} />}
          {board.linked_outcomes?.map(outcome => (
            <p key={outcome.outcome_id} className="text-xs text-muted-foreground break-words">
              <Link to="/projects/$projectId/workspace" params={{ projectId }}
                search={{ view: 'roadmap', outcome: outcome.outcome_id }} className={link}>
                <bdi>{outcome.title}</bdi>
              </Link>{' '}
              <Sentence text={t('linked')} values={{ n: outcome.lines }} />
            </p>
          ))}
          <Tasks projectId={projectId} title={t('held')} tasks={board.no_longer_holds} more={board.no_longer_holds_more} held />
          <Tasks projectId={projectId} title={t('never')} tasks={board.never_proved} more={board.never_proved_more} />
        </>}
        <HakimReview key={projectId} projectId={projectId} outcomes={board?.linked_outcomes ?? []} />
      </Panel>
    </section>
  )
}
