import { Rich, tr } from '@/i18n'
import React from 'react';
import { aylulMessage, answerRequest, approveRule, dismissRefusal, previewRule,
  type AylulState, type Pending } from '@/desktop';
import { RulePreviewGuard, type RulePreview } from './rule-preview';

export function ApprovalsPanel({ state, refresh }: { state: AylulState | null; refresh: () => Promise<void> }) {
  if (!state) return null;
  return <section aria-labelledby="requests"><h2 id="requests">{tr('desktop.requests')}</h2>
    {state.pending.length === 0 ? <p>{tr('desktop.nothingIsWaitingForYou')}</p> : <ul>
      {state.pending.map(p => <li key={p.id}>{p.kind === 'request'
        ? <RequestItem item={p} refresh={refresh} />
        : <RefusalItem item={p} refresh={refresh} />}</li>)}
    </ul>}
  </section>;
}

function RequestItem({ item, refresh }: { item: Pending; refresh: () => Promise<void> }) {
  const [note, setNote] = React.useState('');
  const answer = (behavior: 'allow' | 'deny') =>
    void answerRequest(item.id, behavior).then(refresh).catch(e => setNote(aylulMessage(String(e))));
  return <div>
    <ItemContext item={item} />
    <p><Rich text="desktop.claudeCodeAsksToRun" values={{ tool: item.tool, target: item.target }} parts={{ strong: <strong />, code: <code /> }} /></p>
    <button onClick={() => answer('allow')}>{tr('desktop.allowOnce')}</button>
    <button onClick={() => answer('deny')}>{tr('desktop.deny')}</button>
    {note && <p role="alert">{note}</p>}
  </div>;
}

function RefusalItem({ item, refresh }: { item: Pending; refresh: () => Promise<void> }) {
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
    <p><Rich text="desktop.autoModeRefused" values={{ tool: item.tool, target: item.target }} parts={{ strong: <strong />, code: <code /> }} /></p>
    {item.reason && <p>{tr('desktop.reason', { reason: item.reason })}</p>}
    <label>{tr('desktop.ruleToAllowItInThisProject')}
      <input value={rule} onChange={e => { guard.invalidate(); setRule(e.target.value); setPlan(null); }} /></label>
    {!item.proposedRule && <p>{tr('desktop.aylulCouldNotProposeANarrowRule')}</p>}
    {plan ? <>
      <p><Rich text="desktop.aylulWillChangeABackupIsKept" values={{ path: plan.path }} parts={{ code: <code /> }} /></p>
      <pre>{plan.lines.join('\n') || tr('desktop.theRuleIsAlreadyThere')}</pre>
      <button onClick={() => {
        const approved = guard.approval(plan);
        void approveRule(item.id, approved.rule, approved.before).then(refresh).catch(fail);
      }}>{tr('desktop.approveRule')}</button>
    </> : <button disabled={!rule.trim()} onClick={() => void guard.load(rule, value => previewRule(item.id, value))
      .then(next => { if (next) setPlan(next); }).catch(fail)}>{tr('desktop.preview')}</button>}
    <button onClick={() => void dismissRefusal(item.id).then(refresh).catch(fail)}>{tr('desktop.dismiss')}</button>
    {item.held ? <p>{tr('desktop.claudeIsWaitingAfterApprovalItTries')}</p>
      : <p>{tr('desktop.afterApprovalAskClaudeToTryAgain')}</p>}
    {note && <p role="alert">{note}</p>}
  </div>;
}

function ItemContext({ item }: { item: Pending }) {
  return <p><Rich text="desktop.projectSession" values={{ project: item.project || tr('desktop.unknownProject'), sessionId: item.sessionId }} parts={{ code: <code />, code2: <code /> }} /></p>;
}
