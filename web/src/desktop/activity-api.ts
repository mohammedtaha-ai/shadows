import { tr } from '@/i18n'
import {nativeCall as invoke} from './native';

type Step = { at: string; tool: string; target: string; summary: string };
/** `waiting`: blocked on the person. `idle`: finished its turn and needs nothing. */
export type Session = {
  id: string; agent: 'claude_code'; project: string; state: 'running' | 'waiting' | 'idle' | 'ended';
  startedAt: string; updatedAt: string; lastStep: Step | null; lastMessage: string | null;
};
export type Pending = {
  id: string; kind: 'request' | 'refusal'; sessionId: string; project: string; tool: string; target: string;
  reason: string | null; proposedRule: string | null; at: string; held: boolean;
};
export type AylulState = { sessions: Session[]; pending: Pending[]; hooksInstalled: boolean };
/** A preview; `before` goes back with the approval so a file changed since is not overwritten. */
export type Plan = { path: string; lines: string[]; before: string };

const call = <T>(method: string, params: object = {}) => invoke<T>('aylul_call', { method, params });

export const getState = () => call<AylulState>('state');
export const answerRequest = (id: string, behavior: 'allow' | 'deny') => call<null>('request.answer', { id, behavior });
export const previewRule = (id: string, rule: string) => call<Plan>('refusal.preview', { id, rule });
export const approveRule = (id: string, rule: string, before: string) =>
  call<{ backupPath: string }>('refusal.approve', { id, rule, before });
export const dismissRefusal = (id: string) => call<null>('refusal.dismiss', { id });
export const previewHooks = () => call<Plan>('hooks.preview');
export const installHooks = (before: string) => call<{ backupPath: string }>('hooks.install', { before });

const MESSAGES: Record<string, string> = {
  sidecar_unavailable: tr('desktop.aylulsLocalServiceIsNotRunningRestart'),
  sidecar_timeout: tr('desktop.aylulsLocalServiceDidNotAnswerTry'),
  not_pending: tr('desktop.thisItemWasAlreadyAnsweredOrHas'),
  rule_too_broad: tr('desktop.thatRuleWouldAllowTooMuchName'),
  project_unknown: tr('desktop.aylulDoesNotKnowThisSessionsProject'),
  settings_invalid: tr('desktop.theSettingsFileIsNotValidJson'),
  settings_changed: tr('desktop.theSettingsFileChangedSinceThePreview'),
  preview_mismatch: tr('desktop.theRuleChangedSinceThePreviewPreview'),
  hook_exe_missing: tr('desktop.hookExeMissing'),
};
export const aylulMessage = (code: string) => MESSAGES[code] ?? tr('desktop.unableToCompleteThisActionPleaseRetry');
