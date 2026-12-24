// One job: the project's terminals in the side panel: one shown, all listed.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { cn } from 'cn'
import { Plus, SquareTerminal, X } from 'lucide-react'
import { closeTerminal, openTerminal, terminalsQuery, type TerminalView } from '@/api/terminals'
import type { PanelProps } from '@/app/panels'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'
import { TerminalScreen } from './screen'

const nameOf = (terminal: TerminalView) => `Terminal ${terminal.number}`

export function TerminalPanel({ context: { projectId }, state, onState }: PanelProps<{ terminal: string }>) {
  const cache = useQueryClient()
  const query = terminalsQuery(projectId)
  const terminals = useQuery(query)
  const refresh = () => cache.invalidateQueries({ queryKey: query.queryKey })
  const open = useMutation({
    retry: false, mutationFn: () => openTerminal(projectId, 80, 24),
    onSuccess: async terminal => {
      cache.setQueryData(query.queryKey, held => [...held ?? [], terminal])
      onState({ terminal: terminal.id })
      await refresh()
    },
  })
  const close = useMutation({ retry: false, mutationFn: (terminal: string) => closeTerminal(projectId, terminal), onSettled: refresh })
  if (terminals.isPending) return <SkeletonContent label="Reading terminals…" layout="detail" />
  if (terminals.isError) return <div className="p-3"><ErrorLine error={terminals.error} onRetry={() => void terminals.refetch()} /></div>
  const list = terminals.data
  const shown = list.find(terminal => terminal.id === state?.terminal) ?? list.at(-1)
  const error = open.error ?? close.error
  if (shown === undefined) {
    return (
      <section aria-label="Terminals" className="grid flex-1 place-content-center justify-items-center gap-3 p-6 text-center">
        <SquareTerminal aria-hidden className="size-6 text-muted-foreground" />
        <p className="max-w-64 text-xs text-muted-foreground">Your own shell in the project’s folder, with its variables and secrets. The agents do not see it.</p>
        <Button size="sm" disabled={open.isPending} onClick={() => open.mutate()}><Plus />{open.isPending ? 'Opening…' : 'Open a terminal'}</Button>
        {error && <ErrorLine error={error} />}
      </section>
    )
  }
  return (
    <section aria-label="Terminals" className="flex min-h-0 flex-1 flex-col">
      <div className="flex shrink-0 items-center gap-1 overflow-x-auto border-b border-border p-2">
        <div role="tablist" aria-label="Open terminals" className="flex gap-1">
          {list.map(terminal => (
            <span key={terminal.id} className={cn('inline-flex shrink-0 items-center rounded-md text-xs', terminal.id === shown.id ? 'bg-muted font-medium' : 'text-muted-foreground hover:bg-muted/60')}>
              <button type="button" role="tab" aria-selected={terminal.id === shown.id} onClick={() => onState({ terminal: terminal.id })}
                className="rounded-md py-1 pl-2 outline-none focus-visible:ring-3 focus-visible:ring-ring/50">{nameOf(terminal)}</button>
              <button type="button" aria-label={`Close ${nameOf(terminal)}`} title="Close, ending what runs in it" onClick={() => close.mutate(terminal.id)}
                className="grid size-6 place-items-center rounded-md outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50"><X aria-hidden className="size-3" /></button>
            </span>
          ))}
        </div>
        <Button size="icon-xs" variant="ghost" aria-label="New terminal" disabled={open.isPending} onClick={() => open.mutate()}><Plus /></Button>
      </div>
      {error && <div className="px-3 py-1"><ErrorLine error={error} /></div>}
      <TerminalScreen key={shown.id} projectId={projectId} terminal={shown.id} label={nameOf(shown)} onEnded={() => void refresh()} />
    </section>
  )
}
