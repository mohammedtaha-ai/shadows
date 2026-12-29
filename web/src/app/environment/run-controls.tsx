// One job: starting, restarting and stopping one command, and saying how it stands.
import { tr } from '@/i18n'
import { useMutation } from '@tanstack/react-query'
import { cn } from 'cn'
import { ExternalLink, Globe, Play, RotateCw, Square } from 'lucide-react'
import { startCommand, stopCommand, type RunView } from '@/api/environment'
import { Button } from '@/components/ui/button'
import { useOpenInBrowser } from '@/app/browser'
import { capabilities } from '@/desktop'
import { ErrorLine } from '../error-line'

function standing(run: RunView | undefined): { label: string; tone: string } {
  if (run === undefined) return { label: tr('environment.notRunning'), tone: 'bg-faint-foreground' }
  if (run.state === 'running') return { label: tr('environment.running'), tone: 'bg-emerald-500' }
  if (run.state === 'stopped') return { label: tr('environment.stopped'), tone: 'bg-faint-foreground' }
  return run.exit_code === 0 ? { label: tr('environment.finished'), tone: 'bg-emerald-500/60' }
    : { label: run.exit_code == null ? tr('environment.ended') : tr('environment.failedExit', { exit_code: run.exit_code }), tone: 'bg-destructive' }
}

export function RunState({ run }: { run: RunView | undefined }) {
  const { label, tone } = standing(run)
  return (
    <span className="inline-flex items-center gap-1.5 text-xs text-muted-foreground">
      <span aria-hidden className={cn('size-1.5 rounded-full', tone, run?.state === 'running' && 'animate-pulse')} />{label}
      {run?.folder != null && <span title={run.folder}>{tr('environment.inAPlansOwnFolder')}</span>}
    </span>
  )
}

/** The address a running command answers on. The desktop opens it beside the page. */
export function RunAddress({ run }: { run: RunView | undefined }) {
  const openInBrowser = useOpenInBrowser()
  if (run?.state !== 'running' || run.url == null) return null
  const url = run.url
  return (
    <a href={url} target="_blank" rel="noreferrer" dir="ltr"
      onClick={capabilities.browser ? event => { event.preventDefault(); openInBrowser(url) } : undefined}
      className="inline-flex items-center gap-1 rounded font-mono text-xs text-primary underline-offset-4 hover:underline"
    >{url.replace(/^https?:\/\//u, '').replace(/\/$/u, '')}{capabilities.browser ? <Globe aria-label={tr('environment.opensInTheBrowserPanel')} className="size-3" /> : <ExternalLink aria-label={tr('environment.opensInANewTab')} className="size-3" />}</a>
  )
}

export function RunControls({ projectId, command, name, run, disabled, workflow }: {
  projectId: string; command: string; name: string; run: RunView | undefined
  /** The plan whose own folder a Run here works in. */
  workflow?: string
  /** Unsaved edits would not be what runs. */
  disabled?: string
}) {
  const start = useMutation({ retry: false, mutationFn: (restart: boolean) => startCommand(projectId, command, restart, workflow) })
  const stop = useMutation({ retry: false, mutationFn: () => stopCommand(projectId, command) })
  const running = run?.state === 'running'
  const busy = start.isPending || stop.isPending
  const error = start.error ?? stop.error
  return (
    <div className="flex flex-wrap items-center gap-1">
      {running && <Button size="icon-sm" variant="ghost" aria-label={tr('environment.restart', { name })} title={tr('environment.restart2')} disabled={busy}
        onClick={() => start.mutate(true)}><RotateCw /></Button>}
      {running
        ? <Button size="sm" variant="outline" aria-label={tr('environment.stop', { name })} disabled={busy} onClick={() => stop.mutate()}>
            <Square />{stop.isPending ? tr('environment.stopping') : tr('environment.stop2')}</Button>
        : <Button size="sm" variant="outline" aria-label={tr('environment.run2', { name })} title={disabled} disabled={busy || disabled !== undefined}
            onClick={() => start.mutate(false)}><Play />{tr('environment.run')}</Button>}
      {error !== null && <div className="basis-full"><ErrorLine error={error} /></div>}
    </div>
  )
}
