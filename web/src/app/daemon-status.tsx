// One job: telling a person whether the daemon answers, and what to do when
// it does not. Reachability is a real call through the typed client — the
// project list — never a guess.

import { cn } from 'cn'
import { useQuery } from '@tanstack/react-query'
import { CircleAlert } from 'lucide-react'
import type { ReactNode } from 'react'
import { DAEMON_URL } from '@/api/projects'
import { ApiError } from '@/api/error'
import { projectsReachabilityQuery } from '@/api/projects'
import { useProjectConnection } from '@/stream'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Ltr, useMessages } from '@/i18n'
import { sharedMessages } from './shared-messages'

const DAEMON_HOST = new URL(DAEMON_URL).host

/** A dot and a line: connecting, connected, or why not. */
export function ConnectionIndicator({ projectId }: { projectId?: string }) {
  const t = useMessages(sharedMessages)
  const connection = useProjectConnection(projectId)
  // With a project open its stream answers; the list is read only without one.
  const { status, error } = useQuery({ ...projectsReachabilityQuery(projectId !== undefined), enabled: projectId === undefined })

  const [dot, label] =
    connection !== undefined
      ? connection === 'live'
        ? ['bg-success shadow-[0_0_8px_var(--success)]', t('connected')]
        : connection === 'failed'
          ? ['bg-destructive', t('notReachable')]
          : ['animate-pulse bg-faint-foreground', t('connecting')]
      : status === 'success'
      ? ['bg-success shadow-[0_0_8px_var(--success)]', t('connected')]
      : status === 'pending'
        ? ['animate-pulse bg-faint-foreground', t('connecting')]
        : isUnreachable(error)
          ? ['bg-destructive', t('notReachable')]
          : ['bg-destructive', t('daemonError')]

  return (
    <p className="flex items-center gap-2 text-xs text-muted-foreground" aria-live="polite">
      <span aria-hidden className={cn('size-2 shrink-0 rounded-full', dot)} />
      <span className="min-w-0 break-words font-mono text-2xs">
        {label} <span className="inline-block"><Ltr>{DAEMON_HOST}</Ltr></span>
      </span>
    </p>
  )
}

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
  const t = useMessages(sharedMessages)
  return (
    <Alert className="surface-panel max-w-lg border-destructive-border/80 p-5">
      <CircleAlert className="text-destructive" />
      <AlertTitle className="text-sm font-semibold text-destructive-foreground">
        {isUnreachable(error)
          ? <>{t('unreachableBefore')}<Ltr>{DAEMON_URL}</Ltr></>
          : <>{t('answeredErrorBefore')}<Ltr>{DAEMON_URL}</Ltr>{t('answeredErrorAfter')}</>}
      </AlertTitle>
      <AlertDescription className="mt-2.5 space-y-3 text-muted-foreground">
        {isUnreachable(error) ? (
          <>
            <p>{t('startInTerminal')}</p>
            <Command>shadows serve --harness &lt;path to claude.exe&gt;</Command>
            <p>{t('alreadyRunning')}</p>
            <Command>--allow-origin {window.location.origin}</Command>
          </>
        ) : (
          <p>
            {error instanceof ApiError && error.problem.kind === 'daemon' && (
              <code className="me-2 font-mono text-destructive-foreground">
                {error.problem.code}
              </code>
            )}
            <Ltr>{error.message}</Ltr>
          </p>
        )}
        <Button variant="outline" size="sm" onClick={retry} disabled={retrying}>
          {retrying ? t('trying') : t('tryAgain')}
        </Button>
      </AlertDescription>
    </Alert>
  )
}

function Command({ children }: { children: ReactNode }) {
  return (
    <pre dir="ltr" className="overflow-x-auto rounded-lg border border-border/80 bg-input-background px-3.5 py-2.5 font-mono text-xs text-foreground shadow-inner">
      {children}
    </pre>
  )
}

function isUnreachable(error: Error | null): boolean {
  return error instanceof ApiError && error.problem.kind === 'unreachable'
}
