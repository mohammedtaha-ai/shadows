import { tr } from '@/i18n'
import React from 'react';
import { aylulMessage, installHooks, previewHooks, type AylulState, type Plan } from '@/desktop';
import { Button } from '@/components/ui/button'
import { Panel } from '@/components/ui/panel'
import { SkeletonContent } from '@/components/ui/skeleton'
import { Empty, PlanLines, Sentence } from './activity-parts'
import { SessionCard } from './session-card'
import { inOrder } from './session-order'

/** The time, moved on every half minute, so "2 min ago" stays true while nothing else changes. */
function useNow(): number {
  const [now, setNow] = React.useState(Date.now);
  React.useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 30_000);
    return () => clearInterval(timer);
  }, []);
  return now;
}

export function SessionsPanel({ state, failure = null, refresh }: { state: AylulState | null; failure?: string | null; refresh: () => Promise<void> }) {
  const [plan, setPlan] = React.useState<Plan | null>(null);
  const [note, setNote] = React.useState('');
  const now = useNow();
  const fail = (e: unknown) => setNote(aylulMessage(String(e)));
  const title = <h2 id="sessions" className="text-sm font-semibold">{tr('desktop.sessions')}</h2>;
  if (!state) return <section aria-labelledby="sessions" className="space-y-2.5">{title}
    {failure === null ? <SkeletonContent /> : <Empty role="status">{aylulMessage(failure)}</Empty>}</section>;
  return <section aria-labelledby="sessions" className="space-y-2.5">{title}
    {!state.hooksInstalled && <Panel className="space-y-3 text-sm">
      <p>{tr('desktop.claudeCodeIsNotConnectedToAylul')}</p>
      {plan ? <>
        <p><Sentence text="desktop.aylulWillChangeABackupIsKept" values={{ path: plan.path }} /></p>
        <PlanLines>{plan.lines.join('\n')}</PlanLines>
        <div className="flex flex-wrap gap-2">
          <Button onClick={() => void installHooks(plan.before)
            .then(r => { setPlan(null); setNote(r.backupPath ? `Backup: ${r.backupPath}` : ''); return refresh(); })
            .catch(fail)}>{tr('desktop.connect')}</Button>
          <Button variant="outline" onClick={() => setPlan(null)}>{tr('desktop.cancel')}</Button>
        </div>
      </> : <Button onClick={() => void previewHooks().then(setPlan).catch(fail)}>{tr('desktop.connectClaudeCode')}</Button>}
    </Panel>}
    {state.sessions.length === 0 ? <Empty>{tr('desktop.noSessionsYet')}</Empty> : <ul className="space-y-3">
      {inOrder(state.sessions).map(s => <li key={s.id}><SessionCard session={s} now={now} /></li>)}
    </ul>}
    {note && <p role="alert" className="text-sm break-words">{note}</p>}
  </section>;
}
