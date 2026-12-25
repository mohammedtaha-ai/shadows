// One job: a setup script an agent wrote, and the person's answer to it: run it once, change it or clear it.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { type ReactNode, useRef } from 'react'
import { attemptFor, type Attempt } from '@/api/command-id'
import { environmentQuery, invalidateEnvironment, saveEnvironment, saveEnvironmentAnswer, SETUP, startCommand } from '@/api/environment'
import { Button } from '@/components/ui/button'
import { Ltr, useMessages } from '@/i18n'
import { useEnvironment } from '@/stream'
import { ErrorLine } from '../error-line'
import { useMoment } from '../moment'
import { environmentMessages } from './messages'

export function WaitingSetup({ projectId, change, blocked }: {
  projectId: string
  /** Where the script is changed. */
  change: ReactNode
  /** Unsaved edits would not be what is run or cleared. */
  blocked?: string
}) {
  const t = useMessages(environmentMessages)
  const moment = useMoment()
  const cache = useQueryClient()
  const { data: view } = useQuery(environmentQuery(projectId))
  // Says when an agent writes another one meanwhile.
  useEnvironment(projectId)
  const said = useRef<HTMLParagraphElement>(null)
  const clearing = useRef<Attempt | null>(null)
  const settled = { retry: false, onSuccess: () => { said.current?.focus() }, onError: () => { void invalidateEnvironment(cache, projectId) } }
  const run = useMutation({
    ...settled,
    mutationFn: async (digest: string) => {
      await startCommand(projectId, SETUP, false, digest)
      await invalidateEnvironment(cache, projectId)
    },
  })
  const clear = useMutation({
    ...settled,
    mutationFn: async ({ revision, content, platform }: NonNullable<typeof view>) => {
      const next = { ...content, setup: { ...content.setup, [platform]: null } }
      clearing.current = attemptFor(clearing.current, { revision, next })
      await saveEnvironmentAnswer(cache, projectId, await saveEnvironment(projectId, clearing.current.commandId, revision, next))
      clearing.current = null
    },
  })
  const waits = view?.setup_waits ?? undefined
  const busy = run.isPending || clear.isPending
  return <>
    {/* The card goes with its buttons, so the keyboard goes to what they did. */}
    <p ref={said} role="status" tabIndex={-1} className="text-sm outline-none empty:sr-only">
      {waits === undefined && (run.isSuccess ? t('setupStarted') : clear.isSuccess && t('setupCleared'))}
    </p>
    {view !== undefined && waits !== undefined && (
      <section aria-labelledby="setup-waits" className="space-y-3 rounded-lg border border-warning/40 p-3">
        <div className="space-y-1">
          <h2 id="setup-waits" className="text-sm font-medium">{t('setupWaits')}</h2>
          <p className="text-xs text-muted-foreground">{t('setupWaitsAbout')}</p>
          <p className="text-xs text-muted-foreground">
            {!waits.conversation ? t('setupByOutside') : <Link className="font-medium text-accent-line hover:underline"
              to="/projects/$projectId/threads/$threadId" params={{ projectId, threadId: waits.conversation }}>{t('setupByConversation')}</Link>}
            {waits.since && <> · {moment(waits.since)}</>}
          </p>
        </div>
        <pre tabIndex={0} aria-label={t('setupScript')} dir="ltr"
          className="max-h-64 overflow-auto rounded-md bg-muted/40 p-2.5 font-mono text-xs whitespace-pre-wrap [overflow-wrap:anywhere] outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
        ><Ltr>{view.content.setup?.[view.platform as 'linux' | 'macos' | 'windows']}</Ltr></pre>
        <div className="flex flex-wrap items-center gap-2">
          <Button type="button" size="sm" title={blocked} disabled={busy || blocked !== undefined} onClick={() => run.mutate(waits.digest)}>
            {run.isPending ? t('setupStarting') : t('setupRunOnce')}</Button>
          {change}
          <Button type="button" size="sm" variant="ghost" title={blocked} disabled={busy || blocked !== undefined} onClick={() => clear.mutate(view)}>
            {clear.isPending ? t('setupClearing') : t('setupClear')}</Button>
        </div>
        {run.error && <ErrorLine error={run.error} />}
        {clear.error && <ErrorLine error={clear.error} />}
      </section>
    )}
  </>
}
