// One job: the decisions a person can take on a work where it stands, each behind one more question.

import { useQueryClient } from '@tanstack/react-query'
import { useRef, useState } from 'react'
import { invalidateWorks, saveWorkAnswer, takeOverWork, undoWork, type Undoing, type Work, type WorkState } from '@/api/works'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { CopyButton } from '../copy-button'
import { Sentence } from '../sentence'
import { AcceptDialog } from './accept-dialog'
import { actionMessages } from './action-messages'
import { DecisionDialog } from './decision-dialog'
import { HeldNotice } from './held-notice'
import { Refusal } from './refusal'
import { RejectDialog } from './reject-dialog'
import { RemoveDialog } from './remove-dialog'
import { SendBack } from './send-back'
import { useAccept } from './use-accept'
import type { Checked } from './use-proofs'
import { useWorkCommand } from './use-work-command'
import { waitingWords } from './waiting-words'

type Action = 'accept' | 'sendBack' | 'takeOver' | 'reject' | 'undo' | 'remove'

/** What can lead somewhere from each state. Core still decides, and says why when it does not. */
const OFFERED: Record<WorkState, readonly Action[]> = {
  opening: [],
  open: ['takeOver', 'reject'],
  ready: ['accept', 'sendBack', 'takeOver', 'reject'],
  applying: [],
  applied: ['undo', 'remove'],
  undone: ['sendBack', 'remove'],
  rejected: ['sendBack', 'remove'],
  deleted: [],
}

/** What was done, where the page's own sentence about the work does not say it. */
type Said = { key: 'checking' | 'didSendBack' | 'didTakeOver' | 'didUndoNothing' | 'didRemove' } | { key: 'kept'; ref: string }

export function WorkActions({ work, checked, clear }: {
  work: Work
  checked: Checked
  /** Nothing speaks against the result, so accepting it is the step the page points to. */
  clear: boolean
}) {
  const t = useMessages(actionMessages)
  const client = useQueryClient()
  const home = useRef<HTMLElement>(null)
  const sendBackButton = useRef<HTMLButtonElement>(null)
  const [asking, setAsking] = useState<Action | null>(null)
  const [writing, setWriting] = useState(() => waitingWords(work.id) !== '')
  const [first, setFirst] = useState('')
  const [said, setSaid] = useState<Said | null>(null)
  /** Checks that began by an accept are over once the row moved on from what it was then. */
  const [checkingSince, setCheckingSince] = useState('')
  const [stuck, setStuck] = useState<Extract<Undoing, { kind: 'held' }>['reason'] | null>(null)
  const close = () => setAsking(null)

  const accept = useAccept(work, () => { setSaid({ key: 'checking' }); setCheckingSince(work.updated_at) })
  const takeOver = useWorkCommand(
    (_: { take: string }, commandId) => takeOverWork(work.id, commandId),
    async answer => {
      await saveWorkAnswer(client, answer)
      close()
      setSaid({ key: 'didTakeOver' })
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

  const offered = OFFERED[work.state].concat(work.state === 'deleted' && work.applied_commit !== null ? ['undo'] : [])
  const press = (action: Action) => {
    setSaid(null)
    setStuck(null)
    if (action === 'accept') accept.start()
    else if (action === 'sendBack') setWriting(true)
    else setAsking(action)
  }
  const words = said === null || (said.key === 'checking' && checkingSince !== work.updated_at) ? null : said
  return (
    <section ref={home} tabIndex={-1} aria-label={t('actions')} className="space-y-3 rounded-sm outline-none focus-visible:ring-2 focus-visible:ring-ring">
      {offered.length > 0 && <div className="flex flex-wrap gap-2">
        {offered.map(action => (
          <Button key={action} type="button" size="lg" ref={action === 'sendBack' ? sendBackButton : undefined}
            variant={action === 'accept' && clear ? 'default' : action === 'reject' || action === 'remove' ? 'ghost' : 'outline'}
            aria-expanded={action === 'sendBack' ? writing : undefined} onClick={() => press(action)}>{t(action)}</Button>
        ))}
      </div>}
      {writing && offered.includes('sendBack') && <SendBack key={first} work={work} first={first}
        onSent={() => {
          setWriting(false)
          setSaid({ key: 'didSendBack' })
          requestAnimationFrame(() => home.current?.focus())
        }}
        onClose={() => {
          setWriting(false)
          requestAnimationFrame(() => sendBackButton.current?.focus())
        }} />}
      <p role="status" className="text-sm empty:hidden">
        {words !== null && (words.key === 'kept' ? <Sentence text={`${t('didRemove')} ${t('kept')}`} values={{ ref: words.ref }} /> : t(words.key))}
      </p>
      {words?.key === 'didTakeOver' && <p className="flex flex-wrap items-center gap-2 text-sm">
        <span>{t('folder')}</span><bdi dir="ltr" className="min-w-0 font-mono text-xs break-all">{work.folder}</bdi>
        <CopyButton text={work.folder} size="sm" label={t('copyFolder')} />
      </p>}
      <AcceptDialog work={work} accept={accept} checked={checked} home={home}
        onSendBack={start => { setFirst(start); setWriting(true) }} />
      <DecisionDialog open={asking === 'takeOver'} title={t('takeOverTitle')} about={t('takeOverAbout')} home={home}
        confirm={t('takeOverNow')} confirming={t('takingOver')} pending={takeOver.pending}
        onConfirm={() => takeOver.press({ take: work.id })} onClose={close}>
        <Refusal projectId={work.project_id} prefix={work.prefix} error={takeOver.error} />
      </DecisionDialog>
      <RejectDialog work={work} open={asking === 'reject'} home={home} onClose={close} />
      <DecisionDialog open={asking === 'undo'} title={t('undoTitle')} about={t('undoAbout')} home={home}
        confirm={t('undoNow')} confirming={t('undoing')} pending={undo.pending}
        onConfirm={() => { setStuck(null); undo.press({ undo: work.id }) }} onClose={close}>
        {stuck !== null && <HeldNotice prefix={work.prefix} reason={stuck} undoing alert />}
        <Refusal projectId={work.project_id} prefix={work.prefix} error={undo.error} />
      </DecisionDialog>
      <RemoveDialog work={work} open={asking === 'remove'} home={home} onClose={close} onDone={deleted => {
        close()
        setSaid(deleted.kept_ref === null ? { key: 'didRemove' } : { key: 'kept', ref: deleted.kept_ref })
      }} />
    </section>
  )
}
