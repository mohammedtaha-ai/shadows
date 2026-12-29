// One job: the project's commands in the side panel: what runs, and its output as it is printed.
import { tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { cn } from 'cn'
import { Settings2 } from 'lucide-react'
import { useEffect, useRef } from 'react'
import { environmentQuery, SETUP } from '@/api/environment'
import type { PanelProps } from '@/app/panels'
import { buttonVariants } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useEnvironment } from '@/stream'
import { ErrorLine } from '../error-line'
import { RunAddress, RunControls, RunState } from './run-controls'

/** The last lines, following the end unless the reader scrolled up. */
function Output({ lines }: { lines: readonly string[] }) {
  const box = useRef<HTMLDivElement>(null)
  const follow = useRef(true)
  useEffect(() => {
    const node = box.current
    if (node !== null && follow.current) node.scrollTop = node.scrollHeight
  }, [lines])
  return (
    <div ref={box} role="log" aria-label={tr('environment.output')} aria-live="off" dir="ltr" tabIndex={0}
      onScroll={event => {
        const node = event.currentTarget
        follow.current = node.scrollHeight - node.scrollTop - node.clientHeight < 40
      }}
      className="min-h-0 flex-1 overflow-auto bg-muted/30 p-3 font-mono text-xs leading-5 outline-none focus-visible:ring-3 focus-visible:ring-inset focus-visible:ring-ring/50"
    >
      {lines.length === 0 ? <p className="text-faint-foreground">{tr('environment.nothingPrintedYet')}</p>
        : <pre className="whitespace-pre-wrap break-words">{lines.join('\n')}</pre>}
    </div>
  )
}

export function RunPanel({ context: { projectId }, state, onState }: PanelProps<{ command: string }>) {
  const environment = useQuery(environmentQuery(projectId))
  const live = useEnvironment(projectId)
  if (environment.isPending) return <SkeletonContent label={tr('environment.readingTheEnvironment')} layout="detail" />
  if (environment.isError) return <div className="p-3"><ErrorLine error={environment.error} onRetry={() => void environment.refetch()} /></div>
  const { content, platform } = environment.data
  const script = content.setup?.[platform as 'linux' | 'macos' | 'windows']
  const commands = [
    ...(content.commands ?? []).map(({ id, name }) => ({ id, name })),
    ...(script ? [{ id: SETUP, name: tr('environment.setup') }] : []),
  ]
  const settings = (
    <Link to="/projects/$projectId/settings" params={{ projectId }} search={{ section: 'environment' }}
      className={buttonVariants({ variant: 'outline', size: 'sm' })}><Settings2 />{tr('environment.environmentSettings')}</Link>
  )
  if (commands.length === 0) {
    return (
      <section aria-label={tr('environment.projectCommands')} className="grid flex-1 place-content-center justify-items-center gap-3 p-6 text-center">
        <p className="text-sm font-medium">{tr('environment.noCommandsYet')}</p>
        <p className="max-w-64 text-xs text-muted-foreground">{tr('environment.nameTheDevServerTheTestsOr')}</p>
        {settings}
      </section>
    )
  }
  const shown = commands.find(command => command.id === state?.command)
    ?? commands.find(command => live.runs[command.id]?.state === 'running') ?? commands[0]!
  const run = live.runs[shown.id]
  return (
    <section aria-label={tr('environment.projectCommands')} className="flex min-h-0 flex-1 flex-col">
      <div role="tablist" aria-label={tr('environment.commands')} className="flex shrink-0 gap-1 overflow-x-auto border-b border-border p-2">
        {commands.map(command => (
          <button key={command.id} type="button" role="tab" aria-selected={command.id === shown.id}
            onClick={() => onState({ command: command.id })}
            className={cn('inline-flex shrink-0 items-center gap-1.5 rounded-md px-2 py-1 text-xs outline-none focus-visible:ring-3 focus-visible:ring-ring/50',
              command.id === shown.id ? 'bg-muted font-medium' : 'text-muted-foreground hover:bg-muted/60')}
          >
            {live.runs[command.id]?.state === 'running' && <span aria-label={tr('environment.isRunning')} className="size-1.5 rounded-full bg-emerald-500" />}
            <bdi>{command.name}</bdi>
          </button>
        ))}
      </div>
      <header className="flex shrink-0 flex-wrap items-center justify-between gap-2 px-3 py-2">
        <div className="flex items-center gap-3"><RunState run={run} /><RunAddress run={run} /></div>
        <RunControls projectId={projectId} command={shown.id} name={shown.name} run={run} />
      </header>
      <Output key={shown.id} lines={live.lines[shown.id] ?? []} />
      <footer className="flex shrink-0 justify-end border-t border-border p-2">{settings}</footer>
    </section>
  )
}
