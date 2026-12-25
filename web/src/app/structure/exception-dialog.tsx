// One job: granting an exception: the files, the layer they may use, why, and when it ends.

import { useQuery } from '@tanstack/react-query'
import { useId, useState } from 'react'
import { standardsQuery } from '@/api/design'
import type { ExceptionEnd } from '@/api/structures'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { fieldClass, Input } from '@/components/ui/input'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { ReadLine } from '../read-line'
import { structureMessages } from './messages'
import { useStructureChange } from './use-structure-change'

const EMPTY = { path: '', layer: '', reason: '', ends: 'never' as 'never' | 'day' | 'when', day: '', when: '' }

export function ExceptionDialog({ projectId, open, onClose, onGranted }: {
  projectId: string
  open: boolean
  onClose: () => void
  onGranted: () => void
}) {
  const t = useMessages(structureMessages)
  const id = useId()
  // Held here, not in the dialog, so what was typed is there when it opens again.
  const [draft, setDraft] = useState(EMPTY)
  const change = (part: Partial<typeof EMPTY>) => setDraft({ ...draft, ...part })
  const standards = useQuery({ ...standardsQuery(projectId), enabled: open })
  const parts = standards.data?.base.parts.filter(part => part.layers.length > 0) ?? []
  const layer = parts.flatMap(part => part.layers.map(one => ({ name: `${part.name}.${one.id}`, role: one.role }))).find(one => one.name === draft.layer)
  const grant = useStructureChange(projectId, () => { setDraft(EMPTY); onGranted() })
  const ends: ExceptionEnd | null = draft.ends === 'day' ? { on: draft.day } : draft.ends === 'when' ? { when: draft.when.trim() } : null
  const whole = draft.path.trim() !== '' && layer !== undefined && draft.reason.trim() !== ''
    && (draft.ends === 'never' || (draft.ends === 'day' ? draft.day : draft.when.trim()) !== '')
  const submit = () => {
    if (whole && !grant.isPending) grant.mutate({ kind: 'grant', ask: { path: draft.path.trim(), to_layer: draft.layer, reason: draft.reason.trim(), ends } })
  }
  return (
    <Dialog open={open} onOpenChange={next => { if (!next) onClose() }}>
      <DialogContent className="max-h-[calc(100dvh-2rem)] overflow-y-auto">
        <form className="grid gap-4" onSubmit={event => { event.preventDefault(); submit() }}>
          <DialogHeader className="pe-8">
            <DialogTitle>{t('grantTitle')}</DialogTitle>
            <DialogDescription>{t('grantAbout')}</DialogDescription>
          </DialogHeader>
          <div className="space-y-1">
            <label htmlFor={`${id}-path`} className="block font-medium">{t('path')}</label>
            <Input id={`${id}-path`} dir="ltr" spellCheck={false} autoComplete="off" value={draft.path} readOnly={grant.isPending} aria-describedby={`${id}-path-hint`}
              onChange={event => change({ path: event.target.value })} className="font-mono text-xs" />
            <p id={`${id}-path-hint`} className="text-xs text-muted-foreground">{t('pathHint')}</p>
          </div>
          <div className="space-y-1">
            <label htmlFor={`${id}-layer`} className="block font-medium">{t('layer')}</label>
            <ReadLine read={standards} reading={t('layersReading')} unread={t('layersUnread')} />
            <select id={`${id}-layer`} value={layer === undefined ? '' : draft.layer} disabled={parts.length === 0 || grant.isPending} aria-describedby={`${id}-role`}
              onChange={event => change({ layer: event.target.value })} className={fieldClass}>
              <option value="" disabled>{t('pickLayer')}</option>
              {parts.map(part => <optgroup key={part.name} label={part.name}>
                {part.layers.map(one => <option key={one.id} value={`${part.name}.${one.id}`}>{`${part.name}.${one.id}`}</option>)}
              </optgroup>)}
            </select>
            <p id={`${id}-role`} dir="auto" className="text-xs text-muted-foreground empty:hidden">{layer?.role}</p>
          </div>
          <div className="space-y-1">
            <label htmlFor={`${id}-reason`} className="block font-medium">{t('reason')}</label>
            <textarea id={`${id}-reason`} dir="auto" rows={2} value={draft.reason} readOnly={grant.isPending}
              onChange={event => change({ reason: event.target.value })} className={`${fieldClass} block resize-y`} />
          </div>
          <fieldset className="space-y-1.5" disabled={grant.isPending}>
            <legend className="mb-1 font-medium">{t('ends')}</legend>
            {([['never', 'endNever'], ['day', 'endDay'], ['when', 'endWhen']] as const).map(([kind, label]) => (
              <label key={kind} className="flex items-center gap-2"><input type="radio" name={`${id}-ends`} checked={draft.ends === kind} onChange={() => change({ ends: kind })} />{t(label)}</label>
            ))}
            {draft.ends === 'day' && <div className="space-y-1 ps-6">
              <label htmlFor={`${id}-day`} className="block text-xs text-muted-foreground">{t('lastDay')}</label>
              <Input id={`${id}-day`} type="date" dir="ltr" value={draft.day} aria-describedby={`${id}-day-hint`} onChange={event => change({ day: event.target.value })} className="max-w-48" />
              <p id={`${id}-day-hint`} className="text-xs text-muted-foreground">{t('lastDayHint')}</p>
            </div>}
            {draft.ends === 'when' && <div className="space-y-1 ps-6">
              <label htmlFor={`${id}-when`} className="block text-xs text-muted-foreground">{t('condition')}</label>
              <Input id={`${id}-when`} dir="auto" value={draft.when} aria-describedby={`${id}-when-hint`} onChange={event => change({ when: event.target.value })} />
              <p id={`${id}-when-hint`} className="text-xs text-muted-foreground">{t('conditionHint')}</p>
            </div>}
          </fieldset>
          {grant.error !== null && <ErrorLine error={grant.error} />}
          <DialogFooter>
            <Button type="button" variant="outline" onClick={onClose}>{t('cancel')}</Button>
            <Button type="submit" disabled={!whole || grant.isPending}>{t(grant.isPending ? 'giving' : 'give')}</Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
