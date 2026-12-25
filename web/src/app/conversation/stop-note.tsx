// One job: why an agent's work stopped and the way on from there, with the original text folded beside it.

import { CircleAlert } from 'lucide-react'
import type { ReactNode } from 'react'
import type { Operation } from '@/api/threads'
import { useMessages } from '@/i18n'
import { useMoment } from '../moment'
import { directionOf } from '../text-direction'
import { turnStopMessages } from './turn-stop-messages'

/** What signs each program in; the programs' own commands, never run from here. */
const SIGN_IN: Readonly<Record<string, string>> = { 'claude-code': 'claude auth login', codex: 'codex login' }

/** Core's causes, and the one only a task can have: its agent ended by itself and committed nothing. */
export type StoppedBy = NonNullable<Operation['stop_cause']> | 'no_commit'

/** A reply goes on with a message, a task with another try. */
const TITLE = {
  reply: { sign_in: 'signIn', limit: 'limit', restart: 'restart', other: 'failed', no_commit: 'noCommit' },
  task: { sign_in: 'signIn', limit: 'limit', restart: 'restartTask', other: 'failedTask', no_commit: 'noCommit' },
} as const
const NEXT = {
  reply: { sign_in: 'signInOther', limit: 'limitNext', restart: 'restartNext', other: 'otherNext', no_commit: 'otherNext' },
  task: { sign_in: 'signInOtherTask', limit: 'limitNextTask', restart: 'restartNextTask', other: 'otherNextTask', no_commit: 'noCommitNext' },
} as const

export function StopNote({ of, by, cut = false, limit, harness, label, next, left, original, children }: {
  of: 'reply' | 'task'
  by: StoppedBy
  /** A reply that was interrupted, not one that failed. */
  cut?: boolean
  limit: Operation['limit']
  harness: string
  /** The harness's name. */
  label: string
  /** The person can go on from here: what to do is worth saying. */
  next: boolean
  /** What the work left behind, in the caller's words. */
  left?: ReactNode
  /** The recorded reason, word for word; empty when there is none of anybody's. */
  original: string
  children?: ReactNode
}) {
  const t = useMessages(turnStopMessages)
  const moment = useMoment()
  const title = t(of === 'reply' && by === 'other' && cut ? 'cut' : TITLE[of][by], { cli: label })
  const command = by === 'sign_in' ? SIGN_IN[harness] : undefined
  return (
    <section data-turn-stop={of === 'reply' || undefined} data-attempt-end={of === 'task' || undefined} aria-label={title}
      className="surface-panel space-y-2 rounded-xl px-4 py-3 text-sm">
      <p className="flex items-center gap-2 font-medium text-foreground">
        <CircleAlert aria-hidden className="size-4 shrink-0 text-warning" />
        <span>{title}</span>
      </p>
      {by === 'limit' && <p className="text-muted-foreground">
        {t('limitEnds', { time: limit?.reported === true && limit.resets_at !== null ? moment(limit.resets_at * 1000) : t('timeUnknown') })}
      </p>}
      {next && (command !== undefined ? <div className="space-y-1.5 text-muted-foreground">
        <p>{t(of === 'reply' ? 'signInCommand' : 'signInCommandTask')}</p>
        <p><code dir="ltr" className="rounded bg-muted px-1.5 py-0.5 font-mono text-xs text-foreground select-all">{command}</code></p>
        {harness === 'codex' && <p>{t('signInCodexHome', { name: 'CODEX_HOME' })}</p>}
      </div> : <p className="text-muted-foreground">{t(NEXT[of][by])}</p>)}
      {left}
      {/* A task's page holds one note, so a reason that is all there is to know stands open. */}
      {original !== '' && <details open={of === 'task' && by === 'other'} className="text-xs text-muted-foreground">
        <summary className="w-fit cursor-pointer rounded outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/60">{t('original')}</summary>
        <p dir={directionOf(original)} className="mt-1.5 rounded-lg bg-muted/50 px-3 py-2 text-start break-words whitespace-pre-wrap">{original}</p>
      </details>}
      {children}
    </section>
  )
}
