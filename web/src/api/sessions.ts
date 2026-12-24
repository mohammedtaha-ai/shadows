// A thread's harness session in the cache: its choices and its slash commands.
import { queryOptions, type QueryClient } from '@tanstack/react-query'
import { writeSaved } from './saved-answer'
import type { components } from './schema'
import { client, unwrap } from './transport'

export const sessionKeys = {
  choices: (threadId: string) => ['threads', threadId, 'session'] as const,
  commands: (threadId: string) => ['threads', threadId, 'commands'] as const,
}
const NONE: readonly never[] = []
// Never on a timer or on focus: an open session answers what it holds, and the
// stream says when that changes. A failure shows a Retry at once, never silent retries.
export function sessionQuery(threadId: string) {
  return queryOptions({ queryKey: sessionKeys.choices(threadId), queryFn: () => openSession(threadId),
    staleTime: Infinity, refetchOnWindowFocus: false, retry: false })
}
// The stream owns command frame types; the cache preserves its supplied list.
export function commandsQuery<T>(threadId: string) {
  return queryOptions({ queryKey: sessionKeys.commands(threadId), queryFn: (): readonly T[] => NONE,
    enabled: false, staleTime: Infinity })
}
export function replaceCommands<T>(client: QueryClient, threadId: string, list: readonly T[]) {
  client.setQueryData(sessionKeys.commands(threadId), list)
}
// A changed harness: the old harness's list is not the new one's.
export function clearCommands(client: QueryClient, threadId: string) {
  client.setQueryData(sessionKeys.commands(threadId), NONE)
}
/** Kept answers that moved the model before the stream showed the move. */
const ahead = new WeakSet<SessionChoices>()
export function replaceChoices(client: QueryClient, threadId: string, choices: SessionChoices) {
  const queryKey = sessionKeys.choices(threadId)
  const state = client.getQueryState<SessionChoices>(queryKey)
  if (state?.data === undefined) return
  // Until the stream shows the move, a report that names another model may be older than the
  // answer kept here, or newer when the move's own report was lost. The session itself says
  // which; a report during that read asks again, so the read never misses it.
  const reading = state.fetchStatus === 'fetching'
  if (ahead.has(state.data) && (reading || choices.current.model !== state.data.current.model)) {
    void client.invalidateQueries({ queryKey, exact: true })
    return
  }
  // Session opening emits intermediate choices; its final answer is authoritative.
  if (reading) return
  ahead.delete(state.data)
  client.setQueryData(queryKey, choices)
}
// A changed harness: forget the old session's choices and open the new one's.
export function reopenSession(client: QueryClient, threadId: string) {
  clearCommands(client, threadId)
  void client.resetQueries({ queryKey: sessionKeys.choices(threadId) })
}
export async function saveSessionAnswer(client: QueryClient, threadId: string, choices: SessionChoices) {
  const key = sessionKeys.choices(threadId)
  let moved = false
  await writeSaved<SessionChoices>(client, key, before => {
    moved = before !== undefined && (ahead.has(before) || before.current.model !== choices.current.model)
    return choices
  })
  const kept = client.getQueryData<SessionChoices>(key)
  if (moved && kept !== undefined) ahead.add(kept)
}

export type Choice = components['schemas']['Choice']

export type SessionChoices = components['schemas']['SessionChoices']

export type AccountLimits = components['schemas']['AccountLimits']

export type TurnSettings = components['schemas']['TurnSettings']

/** Opens the thread's harness session if it is not open; answers what it
 * offers now. Idempotent: an open session answers what it holds. */
export function openSession(threadId: string): Promise<SessionChoices> {
  return unwrap(client.POST('/api/threads/{id}/session', { params: { path: { id: threadId } } }))
}

/** Sets the thread's session to `model` at once, opening it if needed;
 * answers what it offers now, the new model's efforts included.
 * The change writes nothing durable, so it carries no command id; an opening
 * it causes issues the thread's MCP grant, as any opening does. */
export function changeModel(threadId: string, model: string): Promise<SessionChoices> {
  return unwrap(
    client.PUT('/api/threads/{id}/session/model', {
      params: { path: { id: threadId } },
      body: { model },
    }),
  )
}

/** Sets the thread's session to `effort` at once, opening it if needed;
 * answers what it offers now. Like a model change, it writes
 * nothing durable and carries no command id. */
export function changeEffort(threadId: string, effort: string): Promise<SessionChoices> {
  return unwrap(
    client.PUT('/api/threads/{id}/session/effort', {
      params: { path: { id: threadId } },
      body: { effort },
    }),
  )
}

export function changeMode(threadId: string, commandId: string, mode: string): Promise<SessionChoices> {
  return unwrap(
    client.PUT('/api/threads/{id}/session/mode', {
      params: { path: { id: threadId } },
      body: { command_id: commandId, mode },
    }),
  )
}

export function stopTask(threadId: string, taskId: string) {
  return unwrap(client.POST('/api/threads/{id}/session/tasks/{task_id}/stop', {
    params: { path: { id: threadId, task_id: taskId } },
  }))
}
