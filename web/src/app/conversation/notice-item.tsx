/* eslint-disable react/only-export-components -- The notice's name and title stay beside the item that draws them; the waiting list and the turn box read the same words. */
// One job: an executor's notice drawn as an item of the Planner's activity,
// the look of a tool group, with its report under a header that opens and closes.

import { taskLabel } from '@/api/task-label'
import { cn } from 'cn'
import { Bell, ChevronRight } from 'lucide-react'
import { Suspense, lazy, useState } from 'react'
import type { AgentNotice, AgentReplyNotice, AttemptNotice, RecheckNotice } from '@/api/runs'
import type { ThreadEntry } from '@/api/threads'
import { useMessages } from '@/i18n'
import { type ActivityKey, activityMessages } from './activity-messages'
import { ConflictNotice } from './conflict-notice'
import { inEnglish, type Say } from './say'
import { RecheckNoticeItem } from './recheck-notice'
import { WorkFacts } from '../work-facts'

const LazyReplyText = lazy(async () => ({ default: (await import('./reply-text')).ReplyText }))

const LONG_LINES = 16
const LONG_CHARS = 1200

const english = inEnglish(activityMessages)

/** Who sent it: the executor, by the model it ran on. */
export function noticeName(card: AgentNotice | null, say: Say<ActivityKey> = english): string {
  return card === null ? say('executor') : 'message' in card ? say('taskAgent') : say('executorModel', { model: card.model })
}

/** The outcome as the header says it; a Stop with no reason is the person's own act. */
function outcomeWord({ outcome, reason }: AttemptNotice, say: Say<ActivityKey>): string {
  if (outcome === 'stopped') return say(reason == null ? 'stoppedByYou' : 'outcomeStopped')
  if (outcome === 'committed') return say('outcomeCommitted')
  // Core tells of an attempt that has not ended only to pass on its conflict.
  if (outcome === 'running') return say('outcomeConflict')
  if (outcome === 'failed') return say('outcomeFailed')
  if (outcome === 'interrupted') return say('outcomeInterrupted')
  return outcome
}

/** The header's line, from the card alone. */
export function noticeTitle(card: AgentNotice | null, say: Say<ActivityKey> = english): string {
  if (card === null) return say('executor')
  if ('message' in card) return say(card.reason != null ? 'noReplyFrom' : 'replyFrom', { task: taskLabel(card.task) })
  return say('noticeTitle', { name: noticeName(card, say), task: taskLabel(card.task), attempt: card.attempt, outcome: outcomeWord(card, say) })
}

function AgentReplyItem({ card }: { card: AgentReplyNotice }) {
  const say = useMessages(activityMessages)
  const [open, setOpen] = useState(true)
  return <section aria-label={say('taskAgentReply')} className="surface-panel rounded-xl p-3">
    <button type="button" aria-expanded={open} onClick={() => setOpen(!open)}
      className="flex w-full cursor-pointer items-center gap-2 text-start text-xs font-medium">
      <ChevronRight aria-hidden className={cn('size-4 text-accent-line', open ? 'rotate-90' : 'rtl:-scale-x-100')} />
      {noticeTitle(card, say)}
      <span dir="auto" className="truncate font-normal text-muted-foreground">{card.title}</span>
    </button>
    {open && <div className="mt-2.5 space-y-2 border-t border-border/60 pt-2.5 text-sm">
      <p className="text-xs font-medium text-muted-foreground">{say('plannersQuestion')}</p>
      <p dir="auto" className="whitespace-pre-wrap break-words">{card.message}</p>
      {card.reply != null && <><p className="text-xs font-medium text-muted-foreground">{say('agentsReply')}</p>
        <p dir="auto" className="whitespace-pre-wrap break-words">{card.reply}</p></>}
      {card.reason != null && <p dir="auto" className="whitespace-pre-wrap break-words text-destructive">{card.reason}</p>}
    </div>}
  </section>
}

/** The files an interrupted or stopped attempt left; Core's list, drawn as given. */
function LeftFiles({ files }: { files: string[] | null }) {
  const say = useMessages(activityMessages)
  return <div className="space-y-1.5 text-xs">
    {files === null ? <p className="text-muted-foreground">{say('uncommittedUnknown')}</p>
      : files.length === 0 ? <p className="text-muted-foreground">{say('noUncommitted')}</p>
        : <>
          <p className="font-medium text-muted-foreground">{say('uncommitted')}</p>
          <ul className="font-mono text-2xs text-foreground">
            {files.map(file => <li key={file} dir="auto" className="break-all">{file}</li>)}
          </ul>
        </>}
    <p className="text-muted-foreground">{say('newStart')}</p>
  </div>
}

function Report({ text }: { text: string }) {
  const say = useMessages(activityMessages)
  const long = text.split('\n').length > LONG_LINES || text.length > LONG_CHARS
  const [all, setAll] = useState(false)
  return (
    <div>
      <div className={cn(long && !all && 'max-h-80 overflow-hidden')}>
        <Suspense
          fallback={<p dir="auto" className="text-sm leading-6 whitespace-pre-wrap text-foreground">{text}</p>}
        >
          <LazyReplyText text={text} compact />
        </Suspense>
      </div>
      {long && (
        <button
          type="button"
          onClick={() => setAll(!all)}
          className="mt-1 text-xs font-medium text-accent-line underline underline-offset-2"
        >
          {all ? say('showLess') : say('showMore')}
        </button>
      )}
    </div>
  )
}

/** A notice from an executor, or from Shadows itself. `body` is shown only when the card is missing or unreadable. */
export function NoticeItem({ body, card, recheck = null, projectId = '', sender = 'Executor', answerable = false }: {
  body: string
  card: AgentNotice | null
  recheck?: RecheckNotice | null
  projectId?: string
  sender?: 'Executor' | 'Shadows'
  /** The page has this conversation's message box. */
  answerable?: boolean
}) {
  const say = useMessages(activityMessages)
  const [open, setOpen] = useState(true)
  if (recheck !== null) return <RecheckNoticeItem recheck={recheck} projectId={projectId} body={body} />
  if (card !== null && 'message' in card) return <AgentReplyItem card={card} />
  const conflict = card?.conflict ?? null
  const left = card !== null && (card.outcome === 'interrupted' || card.outcome === 'stopped')
  const saved = card?.saved_files ?? []
  const hasBody = card === null || saved.length > 0 || left || card.report != null || card.reason != null || conflict !== null
  const header = (
    <>
      <Bell aria-hidden className="size-3.5 shrink-0 text-accent-line/85" />
      <span dir="auto" className={cn('font-medium text-foreground')}>
        {card === null ? sender : (
          <>
            {say('noticeHead', { name: noticeName(card, say), task: taskLabel(card.task), attempt: card.attempt })}{' '}
            <span className={cn(card.outcome === 'failed' && 'text-destructive', card.outcome === 'interrupted' && 'text-warning',
              card.outcome === 'stopped' && 'text-muted-foreground')}>{outcomeWord(card, say)}</span>
          </>
        )}
      </span>
      {card !== null && (
        <>
          <span dir="auto" className="min-w-0 truncate font-normal text-muted-foreground">{card.title}</span>
          {card.last_addition && (
            <span className="shrink-0 rounded-full border border-warning/30 bg-warning/10 px-2 py-0.5 text-2xs text-warning">
              {say('lastAddition')}
            </span>
          )}
          {card.commit != null && card.commit !== '' && (
            <span className="ms-auto shrink-0 font-mono text-2xs text-muted-foreground">{card.commit.slice(0, 7)}</span>
          )}
        </>
      )}
    </>
  )
  const lineClass = 'flex w-full items-center gap-2.5 text-start text-xs'
  return (
    <div className="surface-panel rounded-xl p-3">
      {hasBody ? (
        <button
          type="button"
          aria-expanded={open}
          onClick={() => setOpen(!open)}
          className={cn(lineClass, 'text-secondary-foreground transition-colors hover:text-foreground')}
        >
          <ChevronRight
            className={cn('size-4 shrink-0 text-accent-line transition-transform duration-150', open ? 'rotate-90' : 'rtl:-scale-x-100')}
          />
          {header}
        </button>
      ) : (
        <div className={lineClass}>{header}</div>
      )}
      {hasBody && open && (
        <div className="mt-2.5 space-y-2 border-t border-border/60 pt-2.5">
          {card === null ? (
            <p dir="auto" className="text-sm whitespace-pre-wrap text-foreground">{body}</p>
          ) : (
            <>
              {card.reason != null && <p dir="auto" className="text-xs text-destructive">{card.reason}</p>}
              {card.report != null && <Report text={card.report} />}
              <WorkFacts brief notVerified={card.not_verified ?? null} range={card.range ?? null} />
              {saved.length > 0 && <div className="text-xs">
                <p className="font-medium text-muted-foreground">{say('savedFiles')}</p>
                <ul>{saved.map(path => <li key={path} dir="ltr" className="break-all font-mono">{path}</li>)}</ul>
              </div>}
              {(left || card.outcome === 'failed') && (saved.length === 0 || !!card.left_files?.length)
                && <LeftFiles files={card.left_files ?? null} />}
              {conflict !== null && <ConflictNotice conflict={conflict} attemptId={card.attempt_id} answerable={answerable} />}
            </>
          )}
        </div>
      )}
    </div>
  )
}

/** The project files that changed in a turn: the agent's own with its reason, or that it gave
 * none, and those a writer nobody knows changed, which are never called the agent's. */
export function ProjectChangeLine({ entry }: { entry: ThreadEntry }) {
  const say = useMessages(activityMessages)
  const more = typeof entry.card?.more === 'number' ? entry.card.more : 0
  const paths = Array.isArray(entry.card?.paths)
    ? entry.card.paths.filter((path): path is string => typeof path === 'string')
    : []
  const reason = typeof entry.card?.reason === 'string' && entry.card.reason !== '' ? entry.card.reason : null
  return (
    <section aria-label={say('projectChange')} className="surface-panel space-y-1.5 rounded-xl p-3 text-xs">
      <p className="font-medium text-secondary-foreground">{say('changedFiles')}</p>
      <ul className="space-y-0.5 font-mono text-2xs text-muted-foreground">
        {paths.map(path => <li key={path} className="break-all">{path}</li>)}
      </ul>
      {more > 0 && <p className="text-muted-foreground">{say('moreFiles', { count: more })}</p>}
      <p dir="auto" className={cn('text-foreground', reason === null && 'text-faint-foreground')}>
        {reason ?? say(entry.card?.by === 'unknown' ? 'unknownWriter' : 'noReason')}
      </p>
    </section>
  )
}
