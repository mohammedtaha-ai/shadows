import React from 'react';
import { installHooks, previewHooks, type AylulState, type Plan } from '@/desktop';
import { Ltr, useMessages } from '@/i18n';
import { desktopMessages, useAylulMessage } from './messages';

const LABEL = { running: 'stateRunning', waiting: 'stateWaiting', ended: 'stateEnded' } as const;
const projectName = (path: string) => path.split(/[\\/]/).filter(Boolean).at(-1) ?? path;

export function SessionsPanel({ state, refresh }: { state: AylulState | null; refresh: () => Promise<void> }) {
  const t = useMessages(desktopMessages);
  const aylulMessage = useAylulMessage();
  const [plan, setPlan] = React.useState<Plan | null>(null);
  const [note, setNote] = React.useState<React.ReactNode>('');
  const fail = (e: unknown) => setNote(aylulMessage(String(e)));
  if (!state) return <section aria-labelledby="sessions"><h2 id="sessions">{t('sessions')}</h2>
    <p role="status">{aylulMessage('sidecar_unavailable')}</p></section>;
  return <section aria-labelledby="sessions"><h2 id="sessions">{t('sessions')}</h2>
    {!state.hooksInstalled && <div>
      <p>{t('notConnected')}</p>
      {plan ? <>
        <p>{t('willChangeBefore')}<code dir="ltr">{plan.path}</code>{t('willChangeAfter')}</p>
        <pre dir="ltr">{plan.lines.join('\n')}</pre>
        <button onClick={() => void installHooks(plan.before)
          .then(r => { setPlan(null); setNote(r.backupPath ? <>{t('backup')} <Ltr>{r.backupPath}</Ltr></> : ''); return refresh(); })
          .catch(fail)}>{t('connect')}</button>
        <button onClick={() => setPlan(null)}>{t('cancel')}</button>
      </> : <button onClick={() => void previewHooks().then(setPlan).catch(fail)}>{t('connectClaudeCode')}</button>}
    </div>}
    {state.sessions.length === 0 ? <p>{t('noSessions')}</p> : <ul>
      {state.sessions.map(s => <li key={s.id}>
        <strong dir="auto">{projectName(s.project)}</strong> · {t(LABEL[s.state])}
        {s.lastStep && <div>{t('lastStep')} <bdi>{s.lastStep.summary}</bdi></div>}
        {s.lastMessage && <div>{t('claudeSaid')} <bdi>{s.lastMessage}</bdi></div>}
      </li>)}
    </ul>}
    {note && <p role="alert">{note}</p>}
  </section>;
}
