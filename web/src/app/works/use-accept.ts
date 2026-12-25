// One job: letting a result into the person's files: put together aside, shown, and moved only by a last press.

import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'
import {
  acceptPrepared, type CombinedChecks, combinedChecksQuery, type Despite, discardPrepared, type Held, invalidateWork, invalidateWorks, type Prepared, type Preparing, prepareWorks,
  type Work, workRefusal,
} from '@/api/works'
import { overrulePlace } from '../kept-words'
import { type NotPassed, notPassed } from './combined-run'
import { useSettingDraft } from './use-setting-draft'
import { useWorkCommand } from './use-work-command'

/** Core keeps the reason as one line. */
const oneLine = (text: string) => text.trim().replace(/\s+/g, ' ')

/** Nobody waits for the answer: what is left of it is Core's to clear. */
const letGo = (prepared: Prepared) => { void discardPrepared(prepared.id).catch(() => {}) }

export function useAccept(work: Pick<Work, 'id' | 'project_id'>) {
  const client = useQueryClient()
  const [open, setOpen] = useState(false)
  const [offer, setOffer] = useState<Preparing | null>(null)
  const [preparing, setPreparing] = useState(false)
  const [held, setHeld] = useState<Held | null>(null)
  /** The newest run of its checks, when it ran on the very files on offer and did not pass. */
  const [failed, setFailed] = useState<{ run: CombinedChecks; checks: NotPassed } | null>(null)
  const why = useSettingDraft(overrulePlace(work.id), '')
  /** The person's files moved while the dialog was open, so what it shows is newer than what they opened. */
  const [again, setAgain] = useState(false)
  // An answer to an earlier opening of the dialog is not the one on screen.
  const round = useRef(0)
  const standing = useRef<Prepared | null>(null)
  const show = (next: Preparing | null) => {
    standing.current = next?.kind === 'ready' ? next.prepared : null
    setOffer(next)
  }

  /** Core answered for `prepared`. A result put together only to be shown beside it goes. */
  const finish = (prepared: string) => {
    if (standing.current !== null && standing.current.id !== prepared) letGo(standing.current)
    show(null)
    setFailed(null)
  }

  const prepare = useMutation({ networkMode: 'always', mutationFn: () => prepareWorks(work.project_id, [work.id]) })
  const begin = async (moved = false) => {
    const mine = ++round.current
    show(null)
    setHeld(null)
    setFailed(null)
    setAgain(moved)
    setPreparing(true)
    const next = await prepare.mutateAsync().catch((error: unknown) => {
      if (workRefusal(error) !== null) void invalidateWorks(client)
      return null
    })
    // Unread, there is nothing to overrule: the checks run again, which is always right.
    const run = next?.kind !== 'ready' ? null
      : await client.fetchQuery({ ...combinedChecksQuery(work.id), staleTime: 0, retry: false }).catch(() => null)
    if (mine !== round.current) {
      if (next?.kind === 'ready') letGo(next.prepared)
      return
    }
    setPreparing(false)
    show(next)
    const checks = notPassed(run)
    if (run !== null && checks !== null && next?.kind === 'ready' && run.tree === next.prepared.tree) setFailed({ run, checks })
    // Core writes a conflict on the work's own row too.
    if (next?.kind === 'conflict') invalidateWork(client, work.project_id, work.id)
  }

  const accept = useWorkCommand(
    ({ prepared, despite }: { prepared: string; despite: Despite | null }, commandId) => acceptPrepared(commandId, prepared, despite),
    async (answer, { prepared }) => {
      finish(prepared)
      if (answer.kind === 'held') setHeld(answer.reason)
      else setOpen(false)
      if (answer.kind === 'applied') why.settle()
      await invalidateWorks(client)
    },
    (error, { prepared }) => {
      const code = workRefusal(error)?.code
      if (code === undefined) return
      finish(prepared)
      if (code === 'prepare_again') void begin(true)
      else void invalidateWorks(client)
    },
  )

  // Leaving the page is closing the dialog, unless Core may be letting it in.
  const inDoubt = useRef(false)
  useEffect(() => { inDoubt.current = accept.inDoubt })
  useEffect(() => () => {
    round.current += 1
    if (standing.current !== null && !inDoubt.current) letGo(standing.current)
  }, [])

  return {
    open, offer, held, again, preparing,
    unprepared: prepare.error,
    accepting: accept.pending,
    refused: accept.error !== null && workRefusal(accept.error)?.code === 'prepare_again' ? null : accept.error,
    start: () => {
      setOpen(true)
      // An answer was lost: the same result is offered again, under the same command.
      if (standing.current === null || !accept.inDoubt) { accept.forget(); void begin() }
    },
    retry: () => { accept.forget(); void begin() },
    /** The checks that did not pass on these very files; null leaves the result to its checks. */
    over: failed?.checks ?? null,
    why: { text: why.text, write: why.write },
    confirm: () => { if (standing.current !== null) accept.press({ prepared: standing.current.id, despite: null }) },
    /** By the person's word, of the prepared result the run was on: it holds the same files as the one shown. */
    overrule: () => {
      const reason = oneLine(why.text)
      if (failed !== null && reason !== '') accept.press({ prepared: failed.run.prepared, despite: { run: failed.run.id, commit: failed.run.commit, reason } })
    },
    close: () => {
      setOpen(false)
      if (accept.inDoubt) return
      setPreparing(false)
      round.current += 1
      if (standing.current !== null) letGo(standing.current)
      show(null)
    },
  }
}

export type Accept = ReturnType<typeof useAccept>
