import { Rich, tr } from '@/i18n'
import React from 'react';
import { aylulMessage, installHooks, previewHooks, type AylulState, type Plan } from '@/desktop';

const LABEL = { running: tr('desktop.working'), waiting: tr('desktop.waitingForYou'), ended: tr('desktop.ended') } as const;
const projectName = (path: string) => path.split(/[\\/]/).filter(Boolean).at(-1) ?? path;

export function SessionsPanel({ state, refresh }: { state: AylulState | null; refresh: () => Promise<void> }) {
  const [plan, setPlan] = React.useState<Plan | null>(null);
  const [note, setNote] = React.useState('');
  const fail = (e: unknown) => setNote(aylulMessage(String(e)));
  if (!state) return <section aria-labelledby="sessions"><h2 id="sessions">{tr('desktop.sessions')}</h2>
    <p role="status">{aylulMessage('sidecar_unavailable')}</p></section>;
  return <section aria-labelledby="sessions"><h2 id="sessions">{tr('desktop.sessions')}</h2>
    {!state.hooksInstalled && <div>
      <p>{tr('desktop.claudeCodeIsNotConnectedToAylul')}</p>
      {plan ? <>
        <p><Rich text="desktop.aylulWillChangeABackupIsKept" values={{ path: plan.path }} parts={{ code: <code /> }} /></p>
        <pre>{plan.lines.join('\n')}</pre>
        <button onClick={() => void installHooks(plan.before)
          .then(r => { setPlan(null); setNote(r.backupPath ? `Backup: ${r.backupPath}` : ''); return refresh(); })
          .catch(fail)}>{tr('desktop.connect')}</button>
        <button onClick={() => setPlan(null)}>{tr('desktop.cancel')}</button>
      </> : <button onClick={() => void previewHooks().then(setPlan).catch(fail)}>{tr('desktop.connectClaudeCode')}</button>}
    </div>}
    {state.sessions.length === 0 ? <p>{tr('desktop.noSessionsYet')}</p> : <ul>
      {state.sessions.map(s => <li key={s.id}>
        <strong>{projectName(s.project)}</strong> · {LABEL[s.state]}
        {s.lastStep && <div>{tr('desktop.lastStep', { summary: s.lastStep.summary })}</div>}
        {s.lastMessage && <div>{tr('desktop.claudeSaid', { lastMessage: s.lastMessage })}</div>}
      </li>)}
    </ul>}
    {note && <p role="alert">{note}</p>}
  </section>;
}
