// One job: the exceptions the person granted to a project's structure, each with a way to withdraw it.

import { useRef, useState } from 'react'
import type { StructureException } from '@/api/structures'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent } from '@/components/ui/dialog'
import { Ltr, useLocale, useMessages } from '@/i18n'
import { ConfirmPanel } from '../confirm-panel'
import { Sentence } from '../sentence'
import { ExceptionDialog } from './exception-dialog'
import { structureMessages } from './messages'
import { useStructureChange } from './use-structure-change'

export function ExceptionList({ projectId, exceptions }: { projectId: string; exceptions: readonly StructureException[] }) {
  const t = useMessages(structureMessages)
  const home = useRef<HTMLElement>(null)
  const [granting, setGranting] = useState(false)
  const [asking, setAsking] = useState<StructureException | null>(null)
  const [said, setSaid] = useState<'granted' | 'withdrawn' | null>(null)
  // The row whose button opened the question goes away with it.
  const gone = useRef(false)
  const withdraw = useStructureChange(projectId, () => {
    gone.current = true
    setAsking(null)
    setSaid('withdrawn')
  })
  const ask = (exception: StructureException) => {
    gone.current = false
    setSaid(null)
    withdraw.reset()
    setAsking(exception)
  }
  return (
    <section ref={home} tabIndex={-1} aria-label={t('exceptions')} className="space-y-3 rounded-sm outline-none focus-visible:ring-2 focus-visible:ring-ring">
      <div className="space-y-1">
        <h2 className="text-sm font-semibold">{t('exceptions')}</h2>
        <p className="text-xs text-muted-foreground">{t('exceptionsAbout')}</p>
      </div>
      {exceptions.length === 0 ? <p className="text-sm">{t('noExceptions')}</p>
        : <ul className="divide-y divide-border/70 rounded-xl border border-border bg-card">
          {exceptions.map(exception => <ExceptionRow key={exception.id} exception={exception} onWithdraw={() => ask(exception)} />)}
        </ul>}
      <div className="flex flex-wrap items-center gap-3">
        <Button type="button" size="sm" variant="outline" onClick={() => { setSaid(null); setGranting(true) }}>{t('grant')}</Button>
        <p role="status" className="text-xs text-muted-foreground empty:hidden">{said !== null && t(said)}</p>
      </div>
      <ExceptionDialog projectId={projectId} open={granting} onClose={() => setGranting(false)}
        onGranted={() => { setGranting(false); setSaid('granted') }} />
      <Dialog open={asking !== null} onOpenChange={next => { if (!next) setAsking(null) }}>
        <DialogContent finalFocus={() => gone.current ? home.current : true}>
          <ConfirmPanel presentation={{ kind: 'dialog' }} question={<Sentence text={t('withdrawTitle')} values={{ path: asking?.path ?? '' }} />}
            description={t('withdrawAbout')} error={withdraw.error} confirmLabel={t('withdraw')} pendingLabel={t('withdrawing')} pending={withdraw.isPending}
            onConfirm={() => { if (asking !== null) withdraw.mutate({ kind: 'withdraw', exception: asking.id }) }} />
        </DialogContent>
      </Dialog>
    </section>
  )
}

function ExceptionRow({ exception, onWithdraw }: { exception: StructureException; onWithdraw: () => void }) {
  const t = useMessages(structureMessages)
  const { locale } = useLocale()
  const { ends } = exception
  // A day of Core's, in universal time: the reader's own zone would move it.
  const day = ends !== null && 'on' in ends
    ? new Date(`${ends.on}T00:00:00Z`).toLocaleDateString(locale === 'en' ? undefined : locale, { dateStyle: 'medium', timeZone: 'UTC' }) : ''
  const expired = exception.state === 'expired'
  return (
    <li className="flex flex-wrap items-start justify-between gap-3 px-3 py-2.5">
      <div className="min-w-0 flex-1 basis-56 space-y-1 text-sm">
        <p className="flex flex-wrap items-center gap-x-2 gap-y-1">
          <span className="font-mono text-xs break-all"><Ltr>{exception.path}</Ltr></span>
          <span><Sentence text={t('mayUse')} values={{ layer: exception.to_layer }} /></span>
          {expired && <span className="rounded-full bg-muted px-2 py-0.5 text-2xs font-medium text-muted-foreground">{t('ended')}</span>}
        </p>
        <p dir="auto" className="whitespace-pre-wrap break-words">{exception.reason}</p>
        <p className="text-xs text-muted-foreground">
          {ends === null ? t('noEnd') : 'on' in ends ? t(expired ? 'endedAbout' : 'untilDay', { day })
            : <>{t('untilWhen')} <bdi>{ends.when}</bdi></>}
        </p>
      </div>
      <Button type="button" size="sm" variant="outline" aria-label={`${t('withdraw')} · ${exception.path}`} onClick={onWithdraw}>{t('withdraw')}</Button>
    </li>
  )
}
