// One job: a work: the files an agent made apart from the person's, and the way they come in or go.
import { queryOptions, type QueryClient } from '@tanstack/react-query'
import { askAgain } from './ask-again'
import { ApiError, retryLost } from './error'
import { writeSaved } from './saved-answer'
import type { components } from './schema'
import { client, unwrap, unwrapEmpty } from './transport'

type Schemas = components['schemas']

export type WorkOwner = Schemas['WorkOwner']
export type WorkState = Schemas['WorkState']
export type Work = Schemas['Work']
export type AcceptedOver = Schemas['WorkAcceptedOver']
/** A rule of the person's policy that a result does not meet. */
export type PolicyRule = Schemas['WorkPolicyRule']
/** Why a result waits. `checking` waits for its checks, not for the person. */
export type Held = Schemas['WorkHeld']
export type Deleted = Schemas['WorkDeleted']
export type Writer = Schemas['WorkWriter']
/** Its path is from the top of the repository, the work's `prefix` first. */
export type WorkFile = Schemas['WorkFile']
/** A file with everyone who wrote in it. */
export type WrittenFile = Schemas['WorkWrittenFile']
export type WorkChanges = Schemas['WorkChanges']
/** A result combined with the person's branch, aside: nothing of theirs has moved. */
export type Prepared = Schemas['PreparedWorks']
/** The checks of a prepared result's works, run on their files together with the person's. */
export type CombinedChecks = Schemas['CombinedChecks']
/** The person's word over one run that did not pass. */
export type Despite = Schemas['DespiteChecks']
export type Preparing = Schemas['PreparingWorks']
export type Accepting = Schemas['Accepting']
export type Undoing = Schemas['WorkUndone']
/** A work the person finished themselves. */
export type MadeReady = NonNullable<Work['made_ready']>
/** The person's branch, brought into a work that changed the same lines. */
export type BroughtIn = NonNullable<Work['brought_in']>
/** Core's no to a work's command: `code` is matched on, `reason` is Core's own text. */
export type WorkRefusal = Schemas['WorkRefusal']

const workKeys = {
  all: ['works'] as const,
  list: (projectId: string) => ['works', 'list', projectId] as const,
  one: (id: string) => ['works', 'one', id] as const,
  changes: (id: string) => ['works', 'one', id, 'changes'] as const,
  combined: (id: string) => ['works', 'one', id, 'combined-checks'] as const,
  difference: (id: string, path: string) => ['works', 'one', id, 'difference', path] as const,
}

/** Every work of a project in the order they were made, deleted ones too. */
export function worksQuery(projectId: string) {
  return queryOptions({
    queryKey: workKeys.list(projectId), retry: retryLost,
    queryFn: () => unwrap(client.GET('/api/projects/{id}/works', { params: { path: { id: projectId } } })),
  })
}

export function workQuery(id: string) {
  return queryOptions({
    queryKey: workKeys.one(id), retry: retryLost,
    queryFn: () => unwrap(client.GET('/api/works/{work}', { params: { path: { work: id } } })),
  })
}

/** Typing into a work's files sends no event, so an open one is read again while the page is visible. */
export function workChangesQuery(id: string, open: boolean) {
  return queryOptions({
    queryKey: workKeys.changes(id), retry: retryLost,
    queryFn: () => unwrap(client.GET('/api/works/{work}/changes', { params: { path: { work: id } } })),
    refetchInterval: open ? 10_000 : false,
    refetchIntervalInBackground: false,
  })
}

export function workDifferenceQuery(id: string, path: string) {
  return queryOptions({
    queryKey: workKeys.difference(id, path), retry: retryLost,
    queryFn: () => unwrap(client.GET('/api/works/{work}/difference', { params: { path: { work: id }, query: { path } } })),
  })
}

/** The newest run on the combined files; null when there was none. */
export function combinedChecksQuery(id: string) {
  return queryOptions({
    queryKey: workKeys.combined(id), retry: retryLost,
    queryFn: () => unwrap(client.GET('/api/works/{work}/combined-checks', { params: { path: { work: id } } })),
  })
}

/** Combines works with the person's branch, aside. It moves nothing of theirs, so it needs no command. */
export function prepareWorks(projectId: string, works: string[]): Promise<Preparing> {
  return unwrap(client.POST('/api/projects/{id}/works/prepare', { params: { path: { id: projectId } }, body: { works } }))
}

/** The person closed the dialog: what was combined for it goes. */
export function discardPrepared(prepared: string): Promise<void> {
  return unwrapEmpty(client.DELETE('/api/works/prepared/{prepared}', { params: { path: { prepared } } }))
}

/** `despite` names the run that did not pass and the prepared result it ran on; null leaves it to the checks. */
export function acceptPrepared(commandId: string, prepared: string, despite: Despite | null): Promise<Accepting> {
  return unwrap(client.POST('/api/works/accept', { body: { command_id: commandId, prepared, despite } }))
}

export function undoWork(id: string, commandId: string): Promise<Undoing> {
  return unwrap(client.POST('/api/works/{work}/undo', { params: { path: { work: id } }, body: { command_id: commandId } }))
}

/** Answers every work that is rejected now by this. */
export function rejectWork(id: string, commandId: string, includeDependents: boolean): Promise<{ works: string[] }> {
  return unwrap(client.POST('/api/works/{work}/reject', {
    params: { path: { work: id } }, body: { command_id: commandId, include_dependents: includeDependents },
  }))
}

export function deleteWork(id: string, commandId: string, review?: string): Promise<Deleted> {
  return unwrap(client.DELETE('/api/works/{work}', {
    params: { path: { work: id }, query: { command_id: commandId, accept_not_kept: !!review, loss_review: review } },
  }))
}

/** Core reads no request of this kind that is longer, in bytes. It has no rule of its own on the length of the words. */
const LONGEST_REQUEST = 2 * 1024 * 1024

/** Whether these words still go into one `sendBackWork`. */
export function fitsSendBack(words: string): boolean {
  const request = JSON.stringify({ command_id: '0'.repeat(36), words })
  // No character of a text takes more than three bytes for each of its units, so most need no counting.
  return request.length * 3 <= LONGEST_REQUEST || new TextEncoder().encode(request).length <= LONGEST_REQUEST
}

/** The work is open again, and `words` are the next message its agent gets. */
export function sendBackWork(id: string, commandId: string, words: string): Promise<Work> {
  return unwrap(client.POST('/api/works/{work}/send-back', { params: { path: { work: id } }, body: { command_id: commandId, words } }))
}

/** Its agent is stopped and told; the answer's `folder` is where the person works. */
export function takeOverWork(id: string, commandId: string): Promise<Work> {
  return unwrap(client.POST('/api/works/{work}/take-over', { params: { path: { work: id } }, body: { command_id: commandId } }))
}

/** What the person did in a work they took over is its result from now on. It proves nothing, and marks no task done. */
export function makeWorkReady(id: string, commandId: string, words: string): Promise<Schemas['WorkReady']> {
  return unwrap(client.POST('/api/works/{work}/ready', { params: { path: { work: id } }, body: { command_id: commandId, words } }))
}

export async function saveWorkAnswer(client: QueryClient, work: Work): Promise<void> {
  await writeSaved<Work>(client, workKeys.one(work.id), work)
  void client.invalidateQueries({ queryKey: workKeys.list(work.project_id) })
}

/** One work moved on: its own reads, and the list it stands in. */
export function invalidateWork(client: QueryClient, projectId: string, id: string): void {
  void client.invalidateQueries({ queryKey: workKeys.list(projectId) })
  void client.invalidateQueries({ queryKey: workKeys.one(id) })
}

/** A project's stream was away. Every project says so at once when a page opens, and a work's files are slow to read. */
export function askWorksAgain(client: QueryClient): Promise<void> {
  return askAgain(client, workKeys.all)
}

/** An answer that can have moved several works. */
export function invalidateWorks(client: QueryClient): Promise<void> {
  return client.invalidateQueries({ queryKey: workKeys.all })
}

/** The refusal inside a failed call, or null for any other failure. */
export function workRefusal(error: unknown): WorkRefusal | null {
  if (!(error instanceof ApiError) || error.problem.kind !== 'http' || error.problem.status !== 409) return null
  try {
    const { code, reason, works, files } = JSON.parse(error.problem.body) as Record<string, unknown>
    if (typeof code !== 'string' || typeof reason !== 'string') return null
    const texts = (value: unknown) => Array.isArray(value) ? value.filter(item => typeof item === 'string') : []
    return { code, reason, works: texts(works), files: texts(files) }
  } catch { return null }
}
