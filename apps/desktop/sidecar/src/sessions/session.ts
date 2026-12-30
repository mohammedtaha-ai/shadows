import type { HookEvent } from '../protocol.ts';
import { trimStep, type Step } from './steps.ts';

/** `waiting` only while Claude is blocked on the person; `idle` once it finished its turn. */
export type SessionState = 'running' | 'waiting' | 'idle' | 'ended';
export type Session = {
  id: string;
  agent: 'claude_code';
  project: string;
  state: SessionState;
  /** What a waiting session needs; present only while it waits. */
  waitingFor?: 'permission' | 'question';
  startedAt: string;
  updatedAt: string;
  lastStep: Step | null;
  lastMessage: string | null;
};

export const MAX_MESSAGE = 2000;
const WAITING_NOTICES: Record<string, Session['waitingFor']> = {
  permission_prompt: 'permission', elicitation_dialog: 'question', agent_needs_input: 'question',
};

function moveTo(session: Session, state: SessionState, waitingFor?: Session['waitingFor']): void {
  session.state = state;
  if (waitingFor) session.waitingFor = waitingFor;
  else delete session.waitingFor;
}

/** Older versions wrote `waiting` for a finished turn too, without what it waited for: nothing is known to be needed. */
export function readSession(body: string): Session {
  const session = JSON.parse(body) as Session;
  return session.state === 'waiting' && !session.waitingFor ? { ...session, state: 'idle' } : session;
}

/** The session after its last open request was answered: no longer blocked on the person. */
export function afterAnswer(current: Session, at: string): Session {
  if (current.state !== 'waiting') return current;
  const session = { ...current, updatedAt: at };
  moveTo(session, 'running');
  return session;
}

/** The session after one hook event, and the step it added, if any. */
export function applyEvent(current: Session | undefined, event: HookEvent, at: string): { session: Session; step?: Step } {
  const session: Session = current
    ? { ...current, updatedAt: at }
    : { id: event.session_id, agent: 'claude_code', project: '', state: 'running',
        startedAt: at, updatedAt: at, lastStep: null, lastMessage: null };
  // The project root wins; cwd (which follows `cd`) only fills in when the root never arrived.
  if (event.project_dir) session.project = event.project_dir;
  else if (!session.project && event.cwd) session.project = event.cwd;
  switch (event.hook_event_name) {
    case 'SessionStart':
      moveTo(session, 'running');
      break;
    case 'PostToolUse': {
      const step = trimStep(event, at);
      session.lastStep = step;
      moveTo(session, 'running');
      return { session, step };
    }
    case 'PostToolUseFailure':
      moveTo(session, event.is_interrupt ? 'idle' : 'running');
      break;
    case 'PermissionRequest':
      moveTo(session, 'waiting', 'permission');
      break;
    case 'Notification': {
      const need = WAITING_NOTICES[event.notification_type ?? ''];
      if (need) moveTo(session, 'waiting', need);
      else if (event.notification_type === 'idle_prompt') moveTo(session, 'idle');
      break;
    }
    case 'Stop':
      moveTo(session, 'idle');
      if (typeof event.last_assistant_message === 'string') session.lastMessage = clip(event.last_assistant_message);
      break;
    case 'SessionEnd':
      moveTo(session, 'ended');
      break;
  }
  return { session };
}

function clip(text: string): string {
  return text.length > MAX_MESSAGE ? text.slice(0, MAX_MESSAGE - 1) + '…' : text;
}
