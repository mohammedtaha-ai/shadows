// One job: telling a person whether the daemon answers, and what to do when
// it does not. Reachability is a real call through the typed client — the
// project list — never a guess.

import { tr } from '@/i18n'
import { cn } from 'cn'
import { useQuery } from '@tanstack/react-query'
import { CircleAlert, LoaderCircle, PlugZap, Unplug } from 'lucide-react'
import type { ReactNode } from 'react'
import { DAEMON_URL } from '@/api/projects'
import { ApiError } from '@/api/error'
import { projectsReachabilityQuery } from '@/api/projects'
import { useProjectConnection } from '@/stream'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'

const DAEMON_HOST = new URL(DAEMON_URL).host

/** Whether the daemon answers, as one icon with its words beside the pointer. */
export function ConnectionIndicator({ projectId }: { projectId?: string }) {
  const connection = useProjectConnection(projectId)
  // With a project open its stream answers; the list is read only without one.
  const { status, error } = useQuery({ ...projectsReachabilityQuery(projectId !== undefined), enabled: projectId === undefined })
  const state = connection !== undefined
    ? connection === 'live' ? 'connected' : connection === 'failed' ? 'unreachable' : 'connecting'
    : status === 'success' ? 'connected' : status === 'pending' ? 'connecting' : isUnreachable(error) ? 'unreachable' : 'error'
  const { Icon, label, className } = LOOKS[state]
  return (
    <Tooltip>
      <TooltipTrigger render={
        <p aria-live="polite" tabIndex={0} className={cn('grid size-8 place-items-center rounded-lg outline-none focus-visible:ring-3 focus-visible:ring-ring/50', className)}>
          <Icon aria-hidden className={cn('size-4', state === 'connecting' && 'motion-safe:animate-spin')} />
          <span className="sr-only">{label} · {DAEMON_HOST}</span>
        </p>
      } />
      <TooltipContent side="inline-end">{label} · <span className="font-mono">{DAEMON_HOST}</span></TooltipContent>
    </Tooltip>
  )
}

const LOOKS = {
  connected: { Icon: PlugZap, label: tr('common.connected'), className: 'text-success' },
  connecting: { Icon: LoaderCircle, label: tr('common.connecting'), className: 'text-faint-foreground' },
  unreachable: { Icon: Unplug, label: tr('common.notReachable'), className: 'bg-destructive/15 text-destructive-foreground' },
  error: { Icon: Unplug, label: tr('common.daemonError'), className: 'bg-destructive/15 text-destructive-foreground' },
} as const

/** What went wrong reaching the daemon, and the command that fixes the usual case. */
export function DaemonProblem({
  error,
  retry,
  retrying,
}: {
  error: Error
  retry: () => void
  retrying: boolean
}) {
  return (
    <Alert className="surface-panel max-w-lg border-destructive-border/80 p-5">
      <CircleAlert className="text-destructive" />
      <AlertTitle className="text-sm font-semibold text-destructive-foreground">
        {isUnreachable(error)
          ? tr('common.shadowsCantReachItsDaemonAt', { DAEMON_URL })
          : tr('common.theDaemonAtAnsweredWithAnError', { DAEMON_URL })}
      </AlertTitle>
      <AlertDescription className="mt-2.5 space-y-3 text-muted-foreground">
        {isUnreachable(error) ? (
          <>
            <p>{tr('common.startItInATerminal')}</p>
            <Command>{tr('common.shadowsServe')}</Command>
            <p>
              {tr('common.alreadyRunningItMustAllowThisPages')}
            </p>
            <Command>{tr('common.allowOrigin', { origin: window.location.origin })}</Command>
          </>
        ) : (
          <p>
            {error instanceof ApiError && error.problem.kind === 'daemon' && (
              <code className="me-2 font-mono text-destructive-foreground">
                {error.problem.code}
              </code>
            )}
            {error.message}
          </p>
        )}
        <Button variant="outline" size="sm" onClick={retry} disabled={retrying}>
          {retrying ? tr('common.trying') : tr('common.tryAgain')}
        </Button>
      </AlertDescription>
    </Alert>
  )
}

function Command({ children }: { children: ReactNode }) {
  return (
    <pre className="overflow-x-auto rounded-lg border border-border/80 bg-input-background px-3.5 py-2.5 font-mono text-xs text-foreground shadow-inner">
      {children}
    </pre>
  )
}

function isUnreachable(error: Error | null): boolean {
  return error instanceof ApiError && error.problem.kind === 'unreachable'
}
