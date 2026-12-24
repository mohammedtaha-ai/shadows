// One job: starting, restarting and stopping one command, and saying how it stands.
import { useMutation } from '@tanstack/react-query'
import { cn } from 'cn'
import { ExternalLink, Globe, Play, RotateCw, Square } from 'lucide-react'
import { startCommand, stopCommand, type RunView } from '@/api/environment'
import { Button } from '@/components/ui/button'
import { useOpenInBrowser } from '@/app/browser'
import { capabilities } from '@/desktop'
import { ErrorLine } from '../error-line'
import { useMessages } from '@/i18n'
import { environmentMessages } from './messages'

function standing(run: RunView | undefined): { label: 'notRunning' | 'running' | 'stopped' | 'finished' | 'ended' | 'failedExit'; tone: string } {
  if (run === undefined) return { label: 'notRunning', tone: 'bg-faint-foreground' }
  if (run.state === 'running') return { label: 'running', tone: 'bg-emerald-500' }
  if (run.state === 'stopped') return { label: 'stopped', tone: 'bg-faint-foreground' }
  return run.exit_code === 0 ? { label: 'finished', tone: 'bg-emerald-500/60' }
    : { label: run.exit_code == null ? 'ended' : 'failedExit', tone: 'bg-destructive' }
}

export function RunState({ run }: { run: RunView | undefined }) {
  const t = useMessages(environmentMessages)
  const { label, tone } = standing(run)
  return (
    <span className="inline-flex items-center gap-1.5 text-xs text-muted-foreground">
      <span aria-hidden className={cn('size-1.5 rounded-full', tone, run?.state === 'running' && 'motion-safe:animate-pulse')} />{t(label, { code: run?.exit_code ?? '' })}
    </span>
  )
}

/** The address a running command answers on. The desktop opens it beside the page. */
export function RunAddress({ run }: { run: RunView | undefined }) {
  const t = useMessages(environmentMessages)
  const openInBrowser = useOpenInBrowser()
  if (run?.state !== 'running' || run.url == null) return null
  const url = run.url
  return (
    <a href={url} target="_blank" rel="noreferrer" dir="ltr"
      onClick={capabilities.browser ? event => { event.preventDefault(); openInBrowser(url) } : undefined}
      className="inline-flex items-center gap-1 rounded font-mono text-xs text-primary underline-offset-4 hover:underline"
    >{url.replace(/^https?:\/\//u, '').replace(/\/$/u, '')}{capabilities.browser ? <Globe role="img" aria-label={t('opensInBrowser')} className="size-3" /> : <ExternalLink role="img" aria-label={t('opensNewTab')} className="size-3" />}</a>
  )
}

export function RunControls({ projectId, command, name, run, disabled }: {
  projectId: string; command: string; name: string; run: RunView | undefined
  /** Unsaved edits would not be what runs. */
  disabled?: string
}) {
  const t = useMessages(environmentMessages)
  const start = useMutation({ retry: false, mutationFn: (restart: boolean) => startCommand(projectId, command, restart) })
  const stop = useMutation({ retry: false, mutationFn: () => stopCommand(projectId, command) })
  const running = run?.state === 'running'
  const busy = start.isPending || stop.isPending
  const error = start.error ?? stop.error
  return (
    <div className="flex flex-wrap items-center gap-1">
      {running && <Button size="icon-sm" variant="ghost" aria-label={t('restartName', { name })} title={t('restart')} disabled={busy}
        onClick={() => start.mutate(true)}><RotateCw /></Button>}
      {running
        ? <Button size="sm" variant="outline" aria-label={t('stopName', { name })} disabled={busy} onClick={() => stop.mutate()}>
            <Square />{stop.isPending ? t('stopping') : t('stop')}</Button>
        : <Button size="sm" variant="outline" aria-label={t('runName', { name })} title={disabled} disabled={busy || disabled !== undefined}
            onClick={() => start.mutate(false)}><Play className="rtl:-scale-x-100" />{t('run')}</Button>}
      {error !== null && <div className="basis-full"><ErrorLine error={error} /></div>}
    </div>
  )
}
