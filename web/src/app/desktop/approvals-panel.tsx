import React from 'react';
import { answerRequest, approveRule, dismissRefusal, previewRule,
  type AylulState, type Pending } from '@/desktop';
import { useMessages } from '@/i18n';
import { desktopMessages, useAylulMessage } from './messages';
import { RulePreviewGuard, type RulePreview } from './rule-preview';

export function ApprovalsPanel({ state, refresh }: { state: AylulState | null; refresh: () => Promise<void> }) {
  const t = useMessages(desktopMessages);
  if (!state) return null;
  return <section aria-labelledby="requests"><h2 id="requests">{t('requests')}</h2>
    {state.pending.length === 0 ? <p>{t('nothingWaiting')}</p> : <ul>
      {state.pending.map(p => <li key={p.id}>{p.kind === 'request'
        ? <RequestItem item={p} refresh={refresh} />
        : <RefusalItem item={p} refresh={refresh} />}</li>)}
    </ul>}
  </section>;
}

function RequestItem({ item, refresh }: { item: Pending; refresh: () => Promise<void> }) {
  const t = useMessages(desktopMessages);
  const aylulMessage = useAylulMessage();
  const [note, setNote] = React.useState('');
  const answer = (behavior: 'allow' | 'deny') =>
    void answerRequest(item.id, behavior).then(refresh).catch(e => setNote(aylulMessage(String(e))));
  return <div>
    <ItemContext item={item} />
    <p>{t('asksToRunBefore')}<strong dir="ltr">{item.tool}</strong>{t('asksToRunAfter')}<code dir="ltr">{item.target}</code></p>
    <button onClick={() => answer('allow')}>{t('allowOnce')}</button>
    <button onClick={() => answer('deny')}>{t('deny')}</button>
    {note && <p role="alert">{note}</p>}
  </div>;
}

function RefusalItem({ item, refresh }: { item: Pending; refresh: () => Promise<void> }) {
  const t = useMessages(desktopMessages);
  const aylulMessage = useAylulMessage();
  const [rule, setRule] = React.useState(item.proposedRule ?? '');
  const [plan, setPlan] = React.useState<RulePreview | null>(null);
  const [note, setNote] = React.useState('');
  const guard = React.useRef(new RulePreviewGuard()).current;
  const fail = (e: unknown) => {
    if (guard.shouldClear(e)) setPlan(null);
    setNote(aylulMessage(String(e)));
  };
  return <div>
    <ItemContext item={item} />
    <p>{t('refusedBefore')}<strong dir="ltr">{item.tool}</strong>{t('refusedAfter')}<code dir="ltr">{item.target}</code></p>
    {item.reason && <p>{t('reason')} <bdi>{item.reason}</bdi></p>}
    <label>{t('ruleLabel')}
      <input dir="ltr" value={rule} onChange={e => { guard.invalidate(); setRule(e.target.value); setPlan(null); }} /></label>
    {!item.proposedRule && <p>{t('noNarrowRule')}</p>}
    {plan ? <>
      <p>{t('willChangeBefore')}<code dir="ltr">{plan.path}</code>{t('willChangeAfter')}</p>
      <pre dir="ltr">{plan.lines.join('\n') || t('ruleAlreadyThere')}</pre>
      <button onClick={() => {
        const approved = guard.approval(plan);
        void approveRule(item.id, approved.rule, approved.before).then(refresh).catch(fail);
      }}>{t('approveRule')}</button>
    </> : <button disabled={!rule.trim()} onClick={() => void guard.load(rule, value => previewRule(item.id, value))
      .then(next => { if (next) setPlan(next); }).catch(fail)}>{t('preview')}</button>}
    <button onClick={() => void dismissRefusal(item.id).then(refresh).catch(fail)}>{t('dismiss')}</button>
    {item.held ? <p>{t('claudeWaiting')}</p>
      : <p>{t('askAgain')}</p>}
    {note && <p role="alert">{note}</p>}
  </div>;
}

function ItemContext({ item }: { item: Pending }) {
  const t = useMessages(desktopMessages);
  return <p>{t('project')} <code dir={item.project ? 'ltr' : undefined}>{item.project || t('unknownProject')}</code> · {t('session')} <code dir="ltr">{item.sessionId}</code></p>;
}
