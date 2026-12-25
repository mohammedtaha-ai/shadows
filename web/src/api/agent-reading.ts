// One job: what an AYLUL agent may read of the person's projects, and what it remembers.
import { queryOptions } from '@tanstack/react-query'
import { client, unwrap } from './transport'

export interface ReadableProjects {
  project_ids: string[]
  /** What the next choice names, so a choice made in another window is never lost. */
  revision: number
}

/** What Shadows tells the agent each time a conversation with it opens. */
export interface AssistantTold {
  /** Its name, role and instructions; null while its own `CLAUDE.md` stands unread. */
  instructions: string | null
  /** What it calls the person, its add-ons, and how it reads the projects when it may. */
  added: string | null
}

export type NoteContent =
  | { state: 'text'; text: string; hash: string }
  | { state: 'too_large' | 'not_text' }

export type MemoryNote = NoteContent & {
  /** Inside the agent's home, with `/`. */
  path: string
  /** Its text opens every new conversation. The other notes are read when needed. */
  index: boolean
  modified_at: string
  size: number
}

export interface AgentMemory {
  /** The agent's home on this machine. */
  home: string
  /** Whether its program keeps notes here, by its own settings. */
  keeping: 'here' | 'off' | 'elsewhere'
  notes: MemoryNote[]
  /** What stands among the notes and was not opened. */
  unread: { path: string; reason: 'link' | 'too_many' | 'failed'; message: string }[]
}

export type NoteOutcome =
  | { outcome: 'corrected'; hash: string }
  | { outcome: 'forgotten' }
  /** Nothing was written: this is what is there now, null when it is gone. */
  | { outcome: 'changed'; current: MemoryNote | null }
  | { outcome: 'not_done'; message: string }

// Until the document names the routes, their answers are typed here.
type Read<P extends string, T> = (path: P, init: { params: { path: { slug: string } } }) =>
  Promise<{ data?: T; error?: unknown; response: Response }>
type Write<P extends string, T> = (path: P, init: { params: { path: { slug: string } }; body: unknown }) =>
  Promise<{ data?: T; error?: unknown; response: Response }>
const PROJECTS = '/api/aylul/agents/{slug}/projects'
const TOLD = '/api/aylul/agents/{slug}/told'
const MEMORY = '/api/aylul/agents/{slug}/memory'
const NOTE = '/api/aylul/agents/{slug}/memory/note'
const FORGET = '/api/aylul/agents/{slug}/memory/forget'

export function readableProjectsQuery(slug: string) {
  return queryOptions({ queryKey: ['aylul-agent', slug, 'projects'],
    queryFn: () => unwrap((client.GET as unknown as Read<typeof PROJECTS, ReadableProjects>)(
      PROJECTS, { params: { path: { slug } } })) })
}

/** Where the words of one reply may go, and which projects had been read by the time it was written. */
export function replyReachQuery(slug: string, replyId: string) {
  return queryOptions({ queryKey: ['aylul-agent', slug, 'projects', replyId],
    queryFn: () => unwrap((client.GET as unknown as (path: typeof PROJECTS, init: {
      params: { path: { slug: string }; query: { reply: string } }
    }) => Promise<{ data?: ReadableProjects & { drawn_on: string[] }; error?: unknown; response: Response }>)(
      PROJECTS, { params: { path: { slug }, query: { reply: replyId } } })) })
}

export function assistantToldQuery(slug: string) {
  return queryOptions({ queryKey: ['aylul-agent', slug, 'told'],
    queryFn: () => unwrap((client.GET as unknown as Read<typeof TOLD, AssistantTold>)(
      TOLD, { params: { path: { slug } } })) })
}

export function agentMemoryQuery(slug: string) {
  return queryOptions({ queryKey: ['aylul-agent', slug, 'memory'],
    queryFn: () => unwrap((client.GET as unknown as Read<typeof MEMORY, AgentMemory>)(
      MEMORY, { params: { path: { slug } } })) })
}

/** Replaces every project the agent may read. */
export function chooseReadableProjects(
  slug: string, choice: { revision: number; projectIds: string[] }, commandId: string,
): Promise<ReadableProjects> {
  return unwrap((client.PUT as unknown as Write<typeof PROJECTS, ReadableProjects>)(PROJECTS, {
    params: { path: { slug } },
    body: { command_id: commandId, expected_revision: choice.revision, project_ids: choice.projectIds },
  }))
}

/** Puts `text` in the place of the note read at `base`. */
export function correctNote(
  slug: string, note: { path: string; base: string; text: string }, commandId: string,
): Promise<NoteOutcome> {
  return unwrap((client.PUT as unknown as Write<typeof NOTE, NoteOutcome>)(NOTE, {
    params: { path: { slug } }, body: { command_id: commandId, ...note },
  }))
}

/** `base` is null for a note whose text could not be shown. */
export function forgetNote(
  slug: string, note: { path: string; base: string | null }, commandId: string,
): Promise<NoteOutcome> {
  return unwrap((client.POST as unknown as Write<typeof FORGET, NoteOutcome>)(FORGET, {
    params: { path: { slug } }, body: { command_id: commandId, ...note },
  }))
}
