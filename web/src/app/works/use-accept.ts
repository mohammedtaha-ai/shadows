// One job: letting a result into the person's files: put together aside, shown, and moved only by a last press.

import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'
import {
  acceptPrepared, discardPrepared, type Held, invalidateWork, invalidateWorks, type Prepared, type Preparing, prepareWorks,
  type Work, workRefusal,
} from '@/api/works'
import { useWorkCommand } from './use-work-command'

/** Nobody waits for the answer: what is left of it is Core's to clear. */
const letGo = (prepared: Prepared) => { void discardPrepared(prepared.id).catch(() => {}) }

export function useAccept(work: Pick<Work, 'id' | 'project_id'>, onChecking: () => void) {
  const client = useQueryClient()
  const [open, setOpen] = useState(false)
  const [offer, setOffer] = useState<Preparing | null>(null)
  const [held, setHeld] = useState<Held | null>(null)
  /** The person's files moved while the dialog was open, so what it shows is newer than what they opened. */
  const [again, setAgain] = useState(false)
  // An answer to an earlier opening of the dialog is not the one on screen.
  const round = useRef(0)
  const standing = useRef<Prepared | null>(null)
  const show = (next: Preparing | null) => {
    standing.current = next?.kind === 'ready' ? next.prepared : null
    setOffer(next)
  }

  const prepare = useMutation({ networkMode: 'always', mutationFn: () => prepareWorks(work.project_id, [work.id]) })
  const begin = async (moved = false) => {
    const mine = ++round.current
    show(null)
    setHeld(null)
    setAgain(moved)
    const preparing = await prepare.mutateAsync().catch((error: unknown) => {
      if (workRefusal(error) !== null) void invalidateWorks(client)
      return null
    })
    if (mine !== round.current) {
      if (preparing?.kind === 'ready') letGo(preparing.prepared)
      return
    }
    show(preparing)
    // Core writes a conflict on the work's own row too.
    if (preparing?.kind === 'conflict') invalidateWork(client, work.project_id, work.id)
  }

  const accept = useWorkCommand(
    ({ prepared }: { prepared: string }, commandId) => acceptPrepared(commandId, prepared),
    async answer => {
      show(null)
      if (answer.kind === 'held') setHeld(answer.reason)
      else {
        setOpen(false)
        if (answer.kind === 'checking') onChecking()
      }
      await invalidateWorks(client)
    },
    error => {
      const code = workRefusal(error)?.code
      if (code === undefined) return
      show(null)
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
    open, offer, held, again,
    preparing: prepare.isPending,
    unprepared: prepare.error,
    accepting: accept.pending,
    refused: accept.error !== null && workRefusal(accept.error)?.code === 'prepare_again' ? null : accept.error,
    start: () => {
      setOpen(true)
      // An answer was lost: the same result is offered again, under the same command.
      if (standing.current === null || !accept.inDoubt) { accept.forget(); void begin() }
    },
    retry: () => { accept.forget(); void begin() },
    confirm: () => { if (standing.current !== null) accept.press({ prepared: standing.current.id }) },
    close: () => {
      setOpen(false)
      if (accept.inDoubt) return
      round.current += 1
      if (standing.current !== null) letGo(standing.current)
      show(null)
    },
  }
}

export type Accept = ReturnType<typeof useAccept>
