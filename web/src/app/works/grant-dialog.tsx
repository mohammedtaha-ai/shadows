// One job: giving one agent leave to write in the person's own folder, for one work, with its paths and its end.

import { useQueryClient } from '@tanstack/react-query'
import { type RefObject, useId, useState } from 'react'
import { type DirectAsk, grantDirect, invalidateWorkModes } from '@/api/work-modes'
import type { WorkOwner } from '@/api/works'
import { fieldClass, Input } from '@/components/ui/input'
import { useMessages } from '@/i18n'
import { DecisionDialog } from './decision-dialog'
import { grantMessages } from './grant-messages'
import { Refusal } from './refusal'
import { linesOf } from './typed-lines'
import { useWorkCommand } from './use-work-command'
import { WorkName } from './work-name'

export function GrantDialog({ projectId, owner, agent, writes, open, home, onGiven, onClose }: {
  projectId: string
  owner: WorkOwner
  /** Its name as the page shows it. */
  agent: string
  /** What the work said it writes, to start from. */
  writes: readonly string[]
  open: boolean
  home: RefObject<HTMLElement | null>
  onGiven: () => void
  onClose: () => void
}) {
  const t = useMessages(grantMessages)
  const client = useQueryClient()
  const ids = { paths: useId(), hint: useId(), ends: useId(), time: useId() }
  // Held here, not in the dialog, so what was typed is there when it opens again.
  const [paths, setPaths] = useState(() => writes.join('\n'))
  const [timed, setTimed] = useState(false)
  const [time, setTime] = useState({ typed: '', past: false })
  const give = useWorkCommand(
    (ask: DirectAsk, commandId) => grantDirect(projectId, commandId, ask),
    async () => {
      onGiven()
      await invalidateWorkModes(client, projectId)
    },
  )
  const named = linesOf(paths)
  const end = Date.parse(time.typed)
  return (
    <DecisionDialog open={open} title={t('title', { agent })} about={t('about')} home={home}
      confirm={t('give')} confirming={t('giving')} pending={give.pending} blocked={named.length === 0 || (timed && (time.past || Number.isNaN(end)))}
      onConfirm={() => give.press({ owner, agent, paths: named, ends_at: timed ? new Date(end).toISOString() : null })} onClose={onClose}>
      <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
        <dt className="text-muted-foreground">{t('agent')}</dt><dd><bdi>{agent}</bdi></dd>
        <dt className="text-muted-foreground">{t('work')}</dt><dd><WorkName work={{ owner }} /></dd>
      </dl>
      <div className="space-y-1">
        <label htmlFor={ids.paths} className="block font-medium">{t('paths')}</label>
        <textarea id={ids.paths} dir="ltr" rows={3} spellCheck={false} value={paths} readOnly={give.pending} aria-describedby={ids.hint}
          onChange={event => setPaths(event.target.value)} className={`${fieldClass} block resize-y font-mono text-xs`} />
        <p id={ids.hint} className="text-xs text-muted-foreground">{t('pathsHint')}</p>
        {named.length === 0 && <p role="status" className="text-xs text-warning">{t('pathsNone')}</p>}
      </div>
      <fieldset className="space-y-1.5">
        <legend className="mb-1 font-medium">{t('ends')}</legend>
        <label className="flex items-center gap-2"><input type="radio" name={ids.ends} checked={!timed} onChange={() => setTimed(false)} />{t('withWork')}</label>
        <label className="flex items-center gap-2"><input type="radio" name={ids.ends} checked={timed} onChange={() => setTimed(true)} />{t('atTime')}</label>
        {timed && <div className="space-y-1 ps-6">
          <label htmlFor={ids.time} className="block text-xs text-muted-foreground">{t('time')}</label>
          <Input id={ids.time} type="datetime-local" dir="ltr" value={time.typed} aria-invalid={time.past || undefined}
            onChange={event => setTime({ typed: event.target.value, past: Date.parse(event.target.value) <= Date.now() })} className="max-w-60" />
          {time.past && <p role="alert" className="text-xs text-destructive-foreground">{t('timePast')}</p>}
        </div>}
      </fieldset>
      <Refusal projectId={projectId} error={give.error} />
    </DecisionDialog>
  )
}
