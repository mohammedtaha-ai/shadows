// One job: the project's terminals in the side panel: one shown, all listed.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { cn } from 'cn'
import { Plus, SquareTerminal, X } from 'lucide-react'
import { useState } from 'react'
import { closeTerminal, openTerminal, saveOpenedTerminal, terminalsQuery, type TerminalView } from '@/api/terminals'
import type { PanelProps } from '@/app/panels'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent } from '@/components/ui/dialog'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ConfirmPanel } from '../confirm-panel'
import { ErrorLine } from '../error-line'
import { TerminalScreen } from './screen'
import { useMessages } from '@/i18n'
import { terminalMessages } from './messages'

export function TerminalPanel({ context: { projectId }, state, onState }: PanelProps<{ terminal: string }>) {
  const t = useMessages(terminalMessages)
  const nameOf = (terminal: TerminalView) => t('name', { number: terminal.number })
  const cache = useQueryClient()
  const query = terminalsQuery(projectId)
  const terminals = useQuery(query)
  const refresh = () => cache.invalidateQueries({ queryKey: query.queryKey })
  const open = useMutation({
    retry: false, mutationFn: () => openTerminal(projectId, 80, 24),
    onSuccess: async terminal => {
      saveOpenedTerminal(cache, projectId, terminal)
      onState({ terminal: terminal.id })
      await refresh()
    },
  })
  const [asked, setAsked] = useState<string | null>(null)
  const close = useMutation({
    retry: false, mutationFn: (terminal: string) => closeTerminal(projectId, terminal),
    onSuccess: () => setAsked(null), onSettled: refresh,
  })
  const list = terminals.data
  if (list === undefined) {
    return terminals.error === null
      ? <SkeletonContent label={t('reading')} layout="detail" />
      : <div className="p-3"><ErrorLine error={terminals.error} onRetry={() => void terminals.refetch()} /></div>
  }
  const shown = list.find(terminal => terminal.id === state?.terminal) ?? list.at(-1)
  const closing = list.find(terminal => terminal.id === asked)
  const error = open.error
  if (shown === undefined) {
    return (
      <section aria-label={t('terminals')} className="grid flex-1 place-content-center justify-items-center gap-3 p-6 text-center">
        <SquareTerminal aria-hidden className="size-6 text-muted-foreground" />
        <p className="max-w-64 text-xs text-muted-foreground">{t('about')}</p>
        <Button size="sm" disabled={open.isPending} onClick={() => open.mutate()}><Plus />{open.isPending ? t('opening') : t('open')}</Button>
        {error && <ErrorLine error={error} />}
      </section>
    )
  }
  return (
    <section aria-label={t('terminals')} className="flex min-h-0 flex-1 flex-col">
      <div className="flex shrink-0 items-center gap-1 overflow-x-auto border-b border-border p-2">
        <div role="tablist" aria-label={t('openTerminals')} className="flex gap-1">
          {list.map(terminal => (
            <span key={terminal.id} className={cn('inline-flex shrink-0 items-center rounded-md text-xs', terminal.id === shown.id ? 'bg-muted font-medium' : 'text-muted-foreground hover:bg-muted/60')}>
              <button type="button" role="tab" aria-selected={terminal.id === shown.id} onClick={() => onState({ terminal: terminal.id })}
                className="rounded-md py-1 ps-2 outline-none focus-visible:ring-3 focus-visible:ring-ring/50">{nameOf(terminal)}</button>
              <button type="button" aria-label={t('close', { name: nameOf(terminal) })} title={t('closeNote')} onClick={() => { close.reset(); setAsked(terminal.id) }}
                className="grid size-6 place-items-center rounded-md outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50"><X aria-hidden className="size-3" /></button>
            </span>
          ))}
        </div>
        <Button size="icon-xs" variant="ghost" aria-label={t('new')} disabled={open.isPending} onClick={() => open.mutate()}><Plus /></Button>
      </div>
      {error && <div className="px-3 py-1"><ErrorLine error={error} /></div>}
      {terminals.error && <div className="px-3 py-1"><ErrorLine error={terminals.error} onRetry={() => void terminals.refetch()} /></div>}
      <TerminalScreen key={shown.id} projectId={projectId} terminal={shown.id} label={nameOf(shown)} onEnded={() => void refresh()} />
      {/* Core does not say whether something runs in a terminal, so closing one always asks. */}
      <Dialog open={closing !== undefined} onOpenChange={next => { if (!next && !close.isPending) setAsked(null) }}>
        <DialogContent>
          <ConfirmPanel question={closing && t('closeAsk', { name: nameOf(closing) })} description={t('closeWarning')}
            error={close.error} confirmLabel={t('closeIt')} pending={close.isPending} pendingLabel={t('closing')}
            cancelDisabledWhilePending onConfirm={() => { if (closing) close.mutate(closing.id) }} presentation={{ kind: 'dialog' }} />
        </DialogContent>
      </Dialog>
    </section>
  )
}
