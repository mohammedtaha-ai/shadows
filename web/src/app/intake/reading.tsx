// One job: the reading while it goes: how far it is, stopping it, going on, and each area.
import { tr } from '@/i18n'
import { Link } from '@tanstack/react-router'
import type { Intake } from '@/api/intake'
import { Button, buttonVariants } from '@/components/ui/button'
import { ErrorLine } from '../error-line'
import { runsOnText, useRunsOn, NOTHING_CHOSEN } from '../runs-on'
import { Areas } from './areas'
import { useSkipIntake, useStartIntake, useStopIntake } from './use-intake'
import { read, tokens } from './words'

export function Reading({ projectId, view }: { projectId: string; view: Intake }) {
  const stop = useStopIntake(projectId)
  const start = useStartIntake(projectId)
  const skip = useSkipIntake(projectId)
  const runs = useRunsOn(view.reader ?? NOTHING_CHOSEN)
  const done = read(view)
  const failed = view.areas.filter(area => area.state === 'failed').length
  const all = view.areas.length
  const busy = stop.isPending || start.isPending || skip.isPending
  const error = stop.error ?? start.error ?? skip.error
  const writing = view.state === 'report'
  const headline = view.state === 'stopped' ? tr('intake.readingIsStopped')
    : writing ? tr('intake.thePlannerIsWritingTheReport') : tr('intake.readingYourProject')
  return <div className="space-y-4">
    <section aria-label={tr('intake.progress')} className="surface-panel space-y-3 rounded-2xl border border-border p-4">
      <div className="flex flex-wrap items-center gap-3">
        <div className="min-w-0 flex-1 basis-56">
          <h2 className="text-base font-semibold">{headline}</h2>
          <p role="status" className="text-xs text-muted-foreground">
            {tr('intake.ofRead', { done, all: tr('intake.areas', { count: all }) })}{failed > 0 && ` · ${tr('intake.areasFailed', { count: failed })}`} · {tr('intake.aboutTokens', { tokens: tokens(view.estimated_tokens) })}
            {view.reader !== null && <> · <bdi>{runsOnText(view.reader, runs)}</bdi></>}
          </p>
        </div>
        {view.state === 'reading' && <Button variant="outline" disabled={busy} onClick={() => stop.mutate({})}>{tr('intake.stop')}</Button>}
        {view.state === 'stopped' && <>
          <Button disabled={busy} onClick={() => start.mutate({})}>{tr('intake.goOn')}</Button>
          <Button variant="ghost" disabled={busy} onClick={() => skip.mutate({})}>{tr('intake.skip')}</Button>
        </>}
        {writing && failed > 0 && <Button variant="outline" disabled={busy} onClick={() => start.mutate({})}>{tr('intake.tryAgain', { failed: tr('intake.areas', { count: failed }) })}</Button>}
        {writing && (view.thread_id !== null
          ? <Link to="/projects/$projectId/threads/$threadId" params={{ projectId, threadId: view.thread_id }} className={buttonVariants()}>{tr('intake.openThePlanner')}</Link>
          : <Link to="/projects/$projectId/new" params={{ projectId }} className={buttonVariants()}>{tr('intake.askThePlannerForTheReport')}</Link>)}
      </div>
      <div role="progressbar" aria-label={tr('intake.areasRead')} aria-valuenow={done} aria-valuemin={0} aria-valuemax={all}
        className="h-1.5 overflow-hidden rounded-full bg-muted">
        <div className="h-full rounded-full bg-accent-line transition-[width]" style={{ width: `${all === 0 ? 0 : done / all * 100}%` }} />
      </div>
      {view.why !== null && <p dir="auto" className="text-sm text-warning">{view.why}</p>}
      {error && <ErrorLine error={error} />}
    </section>
    <Areas projectId={projectId} areas={view.areas} />
  </div>
}
