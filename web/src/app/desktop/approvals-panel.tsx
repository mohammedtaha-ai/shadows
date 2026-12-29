import { tr } from '@/i18n'
import React from 'react';
import { aylulMessage, answerRequest, approveRule, dismissRefusal, previewRule,
  type AylulState, type Pending } from '@/desktop';
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Panel } from '@/components/ui/panel'
import { Empty, PlanLines, Sentence } from './activity-parts'
import { RulePreviewGuard, type RulePreview } from './rule-preview';

export function ApprovalsPanel({ state, refresh }: { state: AylulState | null; refresh: () => Promise<void> }) {
  if (!state) return null;
  return <section aria-labelledby="requests" className="space-y-2.5"><h2 id="requests" className="text-sm font-semibold">{tr('desktop.requests')}</h2>
    {state.pending.length === 0 ? <Empty>{tr('desktop.nothingIsWaitingForYou')}</Empty> : <ul className="space-y-3">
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
  return <Panel tone="glow" className="space-y-3 text-sm">
    <ItemContext item={item} />
    <p><Sentence text="desktop.claudeCodeAsksToRun" values={{ tool: item.tool, target: item.target }} /></p>
    <div className="flex flex-wrap gap-2">
      <Button onClick={() => answer('allow')}>{tr('desktop.allowOnce')}</Button>
      <Button variant="outline" onClick={() => answer('deny')}>{tr('desktop.deny')}</Button>
    </div>
    {note && <p role="alert">{note}</p>}
  </Panel>;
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
  return <Panel tone="glow" className="space-y-3 text-sm">
    <ItemContext item={item} />
    <p><Sentence text="desktop.autoModeRefused" values={{ tool: item.tool, target: item.target }} /></p>
    {item.reason && <p>{tr('desktop.reason', { reason: item.reason })}</p>}
    <label className="block space-y-1.5">
      <span className="block text-xs text-muted-foreground">{tr('desktop.ruleToAllowItInThisProject')}</span>
      <Input dir="auto" className="font-mono text-xs" value={rule} onChange={e => { guard.invalidate(); setRule(e.target.value); setPlan(null); }} /></label>
    {!item.proposedRule && <p>{tr('desktop.aylulCouldNotProposeANarrowRule')}</p>}
    {plan && <>
      <p><Sentence text="desktop.aylulWillChangeABackupIsKept" values={{ path: plan.path }} /></p>
      <PlanLines>{plan.lines.join('\n') || tr('desktop.theRuleIsAlreadyThere')}</PlanLines>
    </>}
    <div className="flex flex-wrap gap-2">
      {plan ? <Button onClick={() => {
        const approved = guard.approval(plan);
        void approveRule(item.id, approved.rule, approved.before).then(refresh).catch(fail);
      }}>{tr('desktop.approveRule')}</Button>
      : <Button disabled={!rule.trim()} onClick={() => void guard.load(rule, value => previewRule(item.id, value))
        .then(next => { if (next) setPlan(next); }).catch(fail)}>{tr('desktop.preview')}</Button>}
      <Button variant="outline" onClick={() => void dismissRefusal(item.id).then(refresh).catch(fail)}>{tr('desktop.dismiss')}</Button>
    </div>
    <p className="text-xs text-muted-foreground">{item.held ? tr('desktop.claudeIsWaitingAfterApprovalItTries')
      : tr('desktop.afterApprovalAskClaudeToTryAgain')}</p>
    {note && <p role="alert">{note}</p>}
  </Panel>;
}

function ItemContext({ item }: { item: Pending }) {
  return <p className="text-xs text-muted-foreground"><Sentence text="desktop.projectSession" values={{ project: item.project || tr('desktop.unknownProject'), sessionId: item.sessionId }} /></p>;
}
