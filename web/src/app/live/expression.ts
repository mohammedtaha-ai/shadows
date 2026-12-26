// One job: the character's face for each moment of a call.
import type { Expression } from '../../../../apps/desktop/src/features/companion/types.ts'
import type { LiveCall } from './call'

/** Loud enough to be the person talking, not the room. */
const TALKING = 0.22

export function expressionOf(call: LiveCall, now: { loudness: number; voice: boolean }): Expression {
  if (call.phase === 'calling' || call.reconnecting && call.phase === 'talking') return 'thinking'
  if (call.phase === 'ended') return call.problem === null ? 'sleeping' : 'blocked'
  if (now.voice) return 'speaking'
  if (!call.muted && now.loudness > TALKING) return 'listening'
  return call.working ? 'working' : 'idle'
}
