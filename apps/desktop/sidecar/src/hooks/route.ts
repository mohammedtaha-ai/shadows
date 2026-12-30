import type { HookEvent, HookReply } from '../protocol.ts';
import type { Route } from './server.ts';
import type { Sessions } from '../sessions/sessions.ts';
import type { Approvals } from '../approvals/approvals.ts';
import type { AgentSettings } from '../agents/settings.ts';

/** Settles what the event proves, records it, then lets approvals answer the two that wait for the person. */
export function makeRoute(d: { sessions: Sessions; approvals: Approvals; settings: AgentSettings }): Route {
  return async (event: HookEvent, closed: AbortSignal): Promise<HookReply> => {
    d.approvals.observe(event);
    const { step, at } = d.sessions.recordEvent(event);
    if (step) {
      d.approvals.observeStep(event.session_id, step.tool, step.target);
      d.settings.noteGrantUse(event, at);
    }
    if (event.hook_event_name === 'PermissionRequest') {
      const reply = await d.approvals.request(event, closed);
      // Answered here, or in the terminal, which ends the hook. A timeout answers nothing.
      if ((reply.output || closed.aborted) && !d.approvals.asks(event.session_id)) d.sessions.answered(event.session_id);
      return reply;
    }
    if (event.hook_event_name === 'PermissionDenied') return d.approvals.refusal(event, closed);
    return {};
  };
}
