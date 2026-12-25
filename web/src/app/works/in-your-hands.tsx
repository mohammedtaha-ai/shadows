// One job: a work the person took over: where they go on with it, and their word that it is ready.

import { useQueryClient } from '@tanstack/react-query'
import { useId } from 'react'
import { invalidateWorks, makeWorkReady, saveWorkAnswer, type Work } from '@/api/works'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { useMessages } from '@/i18n'
import { CopyButton } from '../copy-button'
import { readyPlace } from '../kept-words'
import { useMoment } from '../moment'
import { actionMessages } from './action-messages'
import { Refusal } from './refusal'
import { useSettingDraft } from './use-setting-draft'
import { useWorkCommand } from './use-work-command'

/** Core keeps the words as one line of so many characters. */
const LONGEST = 300

export function InYourHands({ work, onReady }: { work: Work; onReady: () => void }) {
  const t = useMessages(actionMessages)
  const client = useQueryClient()
  const moment = useMoment()
  const field = useId()
  const note = useId()
  const words = useSettingDraft(readyPlace(work.id), '')
  const ready = useWorkCommand(
    ({ said }: { said: string }, commandId) => makeWorkReady(work.id, commandId, said),
    async answer => {
      words.settle()
      await saveWorkAnswer(client, answer.work)
      onReady()
      await invalidateWorks(client)
    },
  )
  return (
    <form className="max-w-3xl space-y-3 rounded-xl border border-border bg-card p-3" onSubmit={event => {
      event.preventDefault()
      ready.press({ said: words.text.trim() })
    }}>
      <div className="space-y-1">
        <p className="text-sm">{t('yoursSince', { when: work.taken_over_at === null ? '' : moment(work.taken_over_at) })}</p>
        <p className="flex items-center gap-1">
          <bdi dir="ltr" className="min-w-0 font-mono text-xs break-all">{work.folder}</bdi>
          <CopyButton text={work.folder} size="sm" label={t('copyFolder')} />
        </p>
      </div>
      <div className="space-y-1.5">
        <label htmlFor={field} className="block text-sm font-medium">{t('readyLabel')}</label>
        <Input id={field} dir="auto" maxLength={LONGEST} value={words.text} readOnly={ready.pending} aria-describedby={note} onChange={event => words.write(event.target.value)} />
        <p id={note} className="text-xs text-muted-foreground">{t('readyNote')}</p>
      </div>
      {!ready.pending && <Refusal projectId={work.project_id} prefix={work.prefix} error={ready.error} />}
      <Button type="submit" size="lg" disabled={ready.pending}>{t(ready.pending ? 'readying' : 'readyNow')}</Button>
    </form>
  )
}
