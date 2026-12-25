// One job: where a project's agents write, by the person's own settings and permissions.
import { queryOptions, type QueryClient } from '@tanstack/react-query'
import { retryLost } from './error'
import type { Attempt } from './runs'
import { writeSaved } from './saved-answer'
import { client, unwrap } from './transport'
import type { PolicyRule, WorkOwner } from './works'

/** The modes a person can choose as a setting. Writing in their own folder is never one of them. */
export type WorkMode = 'isolated' | 'autonomous'

/** The mode an attempt was started in, as its row keeps it. */
export type AttemptMode = WorkMode | 'direct'
/** Where that mode came from; null for an attempt from before it was recorded. */
export type ModeSource = 'default' | 'project' | 'role' | 'work'

/** The mode that counts, and why. */
export interface EffectiveMode {
  mode: AttemptMode
  from: ModeSource
  stricter_because: null | { kind: 'unreadable_setting' } | { kind: 'no_permission' } | { kind: 'policy'; rule: PolicyRule }
  grant: DirectGrant | null
}

export interface WorkPolicy {
  /** Null: the person gave no limit yet, so the policy is incomplete. */
  max_files: number | null
  max_lines: number | null
  sensitive: string[]
  allow_new_dependencies: boolean
}

export type SavedPolicy = { kind: 'none' } | { kind: 'set'; policy: WorkPolicy } | { kind: 'unreadable' }

/** Leave to write in the person's own folder, for one work. */
export interface DirectGrant {
  id: string
  project_id: string
  owner: WorkOwner
  /** The name the person saw when they gave it. */
  agent: string
  paths: string[]
  /** Null: it ends with the work. */
  ends_at: string | null
  granted_at: string
  ended_at: string | null
}

export interface RoleMode { role: string; set: WorkMode | null; in_force: EffectiveMode }

export interface WorkModes {
  in_force: EffectiveMode
  set: WorkMode | null
  /** Every role whose own setting counts, set or not. */
  roles: RoleMode[]
  policy: SavedPolicy
  /** Files Git does not keep that every work gets a copy of. */
  copies: string[]
  /** The permissions in force. */
  direct: DirectGrant[]
}

// Until the document names the routes, their answers are typed here.
interface Init { params: { path: Record<string, string>; query?: Record<string, string> }; body?: unknown }
type Call = <T>(path: string, init: Init) => Promise<{ data?: T; error?: unknown; response: Response }>
const get = client.GET as unknown as Call
const put = client.PUT as unknown as Call
const post = client.POST as unknown as Call
const remove = client.DELETE as unknown as Call

const modesKey = (projectId: string) => ['work-modes', projectId] as const
const project = (id: string) => ({ path: { id } })

export function workModesQuery(projectId: string) {
  return queryOptions({
    queryKey: modesKey(projectId), retry: retryLost,
    queryFn: () => unwrap(get<WorkModes>('/api/projects/{id}/work-modes', { params: project(projectId) })),
  })
}

/** `role` null is the project's own setting; `mode` null takes a setting away. */
export function setWorkMode(projectId: string, commandId: string, role: string | null, mode: WorkMode | null): Promise<WorkModes> {
  return unwrap(put<WorkModes>('/api/projects/{id}/work-modes', { params: project(projectId), body: { command_id: commandId, role, mode } }))
}

export function setWorkPolicy(projectId: string, commandId: string, policy: WorkPolicy | null): Promise<WorkModes> {
  return unwrap(put<WorkModes>('/api/projects/{id}/work-policy', { params: project(projectId), body: { command_id: commandId, policy } }))
}

/** The whole list each time. */
export function setWorkCopies(projectId: string, commandId: string, copies: string[]): Promise<WorkModes> {
  return unwrap(put<WorkModes>('/api/projects/{id}/work-copies', { params: project(projectId), body: { command_id: commandId, copies } }))
}

export interface DirectAsk { owner: WorkOwner; agent: string; paths: string[]; ends_at: string | null }

export function grantDirect(projectId: string, commandId: string, ask: DirectAsk): Promise<DirectGrant> {
  return unwrap(post<DirectGrant>('/api/projects/{id}/direct-grants', { params: project(projectId), body: { command_id: commandId, ...ask } }))
}

/** Withdrawn while its agent works, it stops the agent. */
export function withdrawDirect(grant: string, commandId: string): Promise<DirectGrant> {
  return unwrap(remove<DirectGrant>('/api/direct-grants/{grant}', { params: { path: { grant }, query: { command_id: commandId } } }))
}

export function saveModesAnswer(client: QueryClient, projectId: string, modes: WorkModes): Promise<void> {
  return writeSaved<WorkModes>(client, modesKey(projectId), modes)
}

export function invalidateWorkModes(client: QueryClient, projectId: string): Promise<void> {
  return client.invalidateQueries({ queryKey: modesKey(projectId) })
}

/** What an attempt's row says of where it ran. Until the document names these, they are typed here. */
export interface AttemptPlace {
  mode?: AttemptMode
  mode_from?: ModeSource | null
  workspace_id?: string | null
}

/** An attempt with where it ran; nothing from a daemon that does not say it. */
export function placeOf(attempt: Attempt): AttemptPlace {
  return attempt as Attempt & AttemptPlace
}
