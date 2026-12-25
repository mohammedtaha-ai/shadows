// One job: the decisions a person can take on a work where it stands, each behind one more question.

import { useQueryClient } from '@tanstack/react-query'
import { useRef, useState } from 'react'
import type { Attempt } from '@/api/runs'
import { invalidateWorks, saveWorkAnswer, takeOverWork, undoWork, type Undoing, type Work, type WorkState } from '@/api/works'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { Sentence } from '../sentence'
import { AcceptDialog } from './accept-dialog'
import { actionMessages } from './action-messages'
import { reviewMessages } from './review-messages'
import { DecisionDialog } from './decision-dialog'
import { DoneDialog } from './done-dialog'
import { HeldNotice } from './held-notice'
import { InYourHands } from './in-your-hands'
import { Refusal } from './refusal'
import { RejectDialog } from './reject-dialog'
import { RemoveDialog } from './remove-dialog'
import { SendBack } from './send-back'
import { UnsentWords } from './unsent-words'
import { useAccept } from './use-accept'
import { useDone } from './use-done'
import type { Checked } from './use-proofs'
import { useWorkCommand } from './use-work-command'
import { standingOf } from './work-state'
import { type Came, hasResult, type Verdict } from './verdict'
import { waitingWords } from './waiting-words'

type Action = 'doneFiles' | 'doneOnly' | 'accept' | 'sendBack' | 'takeOver' | 'reject' | 'undo' | 'remove'

/** Back to its agent: a conversation's own work is spoken of in that conversation. Its checks take a result in, or not,
 * before the person is asked again. */
const fits = (work: Work) => (action: Action) =>
  !(action === 'sendBack' && work.owner.kind === 'thread') && !(action === 'accept' && work.reason?.kind === 'checking')

/** What can lead somewhere from each state. Core still decides, and says why when it does not. */
const OFFERED: Record<WorkState, readonly Action[]> = {
  opening: [],
  open: ['takeOver', 'reject'],
  ready: ['accept', 'sendBack', 'takeOver', 'reject'],
  applying: [],
  applied: ['undo', 'remove'],
  undone: ['remove'],
  rejected: ['remove'],
  deleted: [],
}

/** Its agent gets nothing more about it. */
const OVER: readonly WorkState[] = ['applied', 'undone', 'rejected', 'deleted']

const isYours = (work: Work) => work.state === 'open' && work.taken_over_at !== null

/** A result nobody judged stands as open, and so does one whose task was marked done until Core has sent it on. */
const offeredOf = (work: Work, came: Came, done: boolean): readonly Action[] =>
  // A done mark would send its agent's result on, not what the person makes of it.
  isYours(work) ? ['sendBack', 'reject'] :
  work.state === 'deleted' && work.applied_commit !== null ? ['undo']
    // A state from a newer Core than this page offers nothing.
    : work.state !== 'open' ? OFFERED[work.state] ?? []
    // Buttons that change under the hand are worse than ones that come a moment later.
    : came === 'reading' ? [] : !hasResult(came) ? OFFERED.open : done ? OFFERED.ready : ['doneFiles', 'doneOnly', 'sendBack', 'takeOver', 'reject']

/** What was done, where the page's own sentence about the work does not say it. */
type Said = { key: 'didDone' | 'didUndoNothing' | 'didRemove' } | { key: 'kept'; ref: string }
  /** `before`: the newest try when the words went, which the one they begin comes after. */
  | { key: 'didSendBack'; before: string | undefined }

/** Whether what was done is still so: words on their way are, until the try they began has ended. */
const holds = (said: Said, { state }: Work, newest: Attempt | null) =>
  said.key === 'didDone' ? state === 'open' || state === 'ready'
    : said.key !== 'didSendBack' || newest?.id === said.before || newest?.state === 'running'

export function WorkActions({ work, checked, verdict, came, newest, done, byRules }: {
  work: Work
  checked: Checked
  verdict: Verdict
  came: Came
  /** The task's newest try, wherever it worked. */
  newest: Attempt | null
  /** Its task is marked done. */
  done: boolean
  /** The person's rules may let a finished work in by themselves. */
  byRules: boolean
}) {
  const t = useMessages(actionMessages)
  const verdicts = useMessages(reviewMessages)
  /** Nothing speaks against the result, so taking it in is the step the page points to. */
  const clear = verdict === 'proven'
  const client = useQueryClient()
  const home = useRef<HTMLElement>(null)
  const sendBackButton = useRef<HTMLButtonElement>(null)
  const [asking, setAsking] = useState<Action | null>(null)
  const [writing, setWriting] = useState(() => waitingWords(work.id) !== '')
  const [first, setFirst] = useState('')
  const [said, setSaid] = useState<Said | null>(null)
  const [stuck, setStuck] = useState<Extract<Undoing, { kind: 'held' }>['reason'] | null>(null)
  const close = () => setAsking(null)
  /** Its result is the person's own. */
  const own = work.made_ready !== null

  const accept = useAccept(work)
  /** Whether the files are to come in after the done mark that is being asked about. */
  const [marking, setMarking] = useState<boolean | null>(null)
  const judged = useDone(work, (takeIn, now) => {
    setMarking(null)
    setSaid({ key: 'didDone' })
    if (takeIn && (now === undefined || now.state === 'open' || standingOf(now) === 'ready' || standingOf(now) === 'held')) accept.start()
  })
  const takeOver = useWorkCommand(
    (_: { take: string }, commandId) => takeOverWork(work.id, commandId),
    async answer => {
      await saveWorkAnswer(client, answer)
      close()
    },
  )
  const undo = useWorkCommand(
    (_: { undo: string }, commandId) => undoWork(work.id, commandId),
    async answer => {
      if (answer.kind === 'held') setStuck(answer.reason)
      else {
        close()
        if (answer.commit === null) setSaid({ key: 'didUndoNothing' })
      }
      await invalidateWorks(client)
    },
  )

  const offered = offeredOf(work, came, done).filter(fits(work))
  const press = (action: Action) => {
    setSaid(null)
    setStuck(null)
    if (action === 'accept') accept.start()
    else if (action === 'doneFiles' || action === 'doneOnly') {
      judged.forget()
      if (clear) judged.press(action === 'doneFiles')
      else setMarking(action === 'doneFiles')
    }
    else if (action === 'sendBack') {
      // The words went with a try that came to nothing: the person need not write them again.
      if (came === 'stands' && !isYours(work) && waitingWords(work.id) === '') setFirst(newest?.addition ?? '')
      setWriting(true)
    }
    else setAsking(action)
  }
  return (
    <section ref={home} tabIndex={-1} aria-label={t('actions')} className="space-y-3 rounded-sm outline-none focus-visible:ring-2 focus-visible:ring-ring">
      {isYours(work) && <InYourHands work={work} onReady={() => { requestAnimationFrame(() => home.current?.focus()) }} />}
      {offered.length > 0 && <div className="flex flex-wrap gap-2">
        {offered.map(action => (
          <Button key={action} type="button" size="lg" ref={action === 'sendBack' ? sendBackButton : undefined}
            // What its checks say decides whether a done mark is asked about first.
            disabled={judged.pending || (verdict === 'reading' && (action === 'doneFiles' || action === 'doneOnly'))}
            variant={(action === 'accept' || action === 'doneFiles') && clear ? 'default' : action === 'reject' || action === 'remove' ? 'ghost' : 'outline'}
            aria-expanded={action === 'sendBack' ? writing : undefined} onClick={() => press(action)}>{t(action === 'sendBack' && came === 'stands' && !isYours(work) ? 'sendAgain' : action === 'takeOver' && own ? 'goOn' : action)}</Button>
        ))}
      </div>}
      {offered.includes('doneOnly') && <p className="max-w-2xl text-sm text-muted-foreground">{t(byRules ? 'doneRules' : 'doneAbout')}</p>}
      {(work.state === 'undone' || work.state === 'rejected') && work.owner.kind === 'task' && <p className="max-w-2xl text-sm text-muted-foreground">{t('beginAgain')}</p>}
      {OVER.includes(work.state) && <UnsentWords workId={work.id} home={home} />}
      {judged.error !== null && marking === null && <ErrorLine error={judged.error} />}
      {writing && offered.includes('sendBack') && <SendBack key={first} work={work} first={first}
        onSent={() => {
          setWriting(false)
          setSaid({ key: 'didSendBack', before: newest?.id })
          requestAnimationFrame(() => home.current?.focus())
        }}
        onClose={() => {
          setWriting(false)
          requestAnimationFrame(() => sendBackButton.current?.focus())
        }} />}
      <p role="status" className="text-sm empty:hidden">
        {judged.pending && t('marking')}
        {said !== null && holds(said, work, newest) && (said.key === 'kept' ? <Sentence text={`${t('didRemove')} ${t('kept')}`} values={{ ref: said.ref }} /> : t(said.key))}
      </p>
      <DoneDialog done={judged} takeIn={marking} verdict={verdicts(`verdict_${verdict}`)} home={home} onClose={() => setMarking(null)} />
      <AcceptDialog work={work} marked={said?.key === 'didDone'} accept={accept} checked={checked} home={home}
        onSendBack={start => { setFirst(start); setWriting(true) }} />
      <DecisionDialog open={asking === 'takeOver'} title={t(own ? 'goOnTitle' : 'takeOverTitle')} about={t(own ? 'goOnAbout' : 'takeOverAbout')} home={home}
        confirm={t(own ? 'goOn' : 'takeOverNow')} confirming={t('takingOver')} pending={takeOver.pending}
        onConfirm={() => takeOver.press({ take: work.id })} onClose={close}>
        <Refusal projectId={work.project_id} prefix={work.prefix} error={takeOver.error} />
      </DecisionDialog>
      <RejectDialog work={work} open={asking === 'reject'} home={home} onClose={close} />
      <DecisionDialog open={asking === 'undo'} title={t('undoTitle')} about={t('undoAbout')} home={home}
        confirm={t('undoNow')} confirming={t('undoing')} pending={undo.pending}
        onConfirm={() => { setStuck(null); undo.press({ undo: work.id }) }} onClose={close}>
        {stuck !== null && <HeldNotice work={work} reason={stuck} undoing alert />}
        <Refusal projectId={work.project_id} prefix={work.prefix} error={undo.error} />
      </DecisionDialog>
      <RemoveDialog work={work} open={asking === 'remove'} home={home} onClose={close} onDone={deleted => {
        close()
        setSaid(deleted.kept_ref === null ? { key: 'didRemove' } : { key: 'kept', ref: deleted.kept_ref })
      }} />
    </section>
  )
}
