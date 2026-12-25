// One job: marking a work's task done by the person's word, which says the task is right and not that its files may come in.

import { useQueryClient } from '@tanstack/react-query'
import { useRef } from 'react'
import { markTaskDone, saveTaskRunAnswer } from '@/api/runs'
import { type Work, workQuery } from '@/api/works'
import { donePlace } from '../kept-words'
import { useSettingDraft } from './use-setting-draft'
import { useWorkCommand } from './use-work-command'

/** `onDone` hears whether the person wants the files in too, and the work as it stands once its task is done. */
export function useDone(work: Pick<Work, 'id' | 'owner'>, onDone: (takeIn: boolean, now: Work | undefined) => void) {
  const client = useQueryClient()
  const { owner } = work
  const why = useSettingDraft(donePlace(work.id), '')
  // Not a part of the command: the mark is the same one whatever follows it.
  const takeIn = useRef(false)
  const mark = useWorkCommand(
    ({ reason }: { reason: string | undefined }, commandId) => owner.kind === 'task'
      ? markTaskDone(owner.workflow_id, owner.version, owner.task, commandId, true, reason)
      : Promise.reject(new Error('a conversation has no task to mark')),
    async answer => {
      if (owner.kind === 'task') await saveTaskRunAnswer(client, owner.workflow_id, owner.version, owner.task, answer)
      why.settle()
      // Core sends the result on by the same mark, and the person's rules may have let it in already.
      const now = await client.fetchQuery({ ...workQuery(work.id), staleTime: 0, retry: false }).catch(() => undefined)
      onDone(takeIn.current, now)
    },
  )
  return {
    why: { text: why.text, write: why.write },
    pending: mark.pending,
    error: mark.error,
    press: (files: boolean) => {
      takeIn.current = files
      mark.press({ reason: why.text.trim() || undefined })
    },
    forget: mark.forget,
  }
}
