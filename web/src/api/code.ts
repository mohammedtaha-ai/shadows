import { infiniteQueryOptions, queryOptions, useInfiniteQuery, type QueryClient } from '@tanstack/react-query'
import { useEffect } from 'react'
import { writeSaved } from './saved-answer'
import type { components } from './schema'
import { client, unwrap, unwrapEmpty } from './transport'

export const codeKeys = {
  servers: (projectId: string) => ['projects', projectId, 'code', 'servers'],
  links: (projectId: string) => ['projects', projectId, 'code', 'links'],
  files: (projectId: string) => ['projects', projectId, 'code', 'files'],
  file: (projectId: string, path: string) => ['projects', projectId, 'code', 'file', path],
  difference: (projectId: string, path: string) => ['projects', projectId, 'code', 'difference', path],
  git: (projectId: string) => ['projects', projectId, 'code', 'git'],
  symbols: (projectId: string, words: string) => ['projects', projectId, 'code', 'symbols', words],
}

export type InventoryEntry = components['schemas']['InventoryEntry']
export type ProjectFile = components['schemas']['ProjectFile']
export type SaveOutcome = components['schemas']['SaveOutcome']
export type NotSaved = components['schemas']['NotSaved']
export type AccessTrouble = components['schemas']['AccessTrouble']
export type FileDifference = components['schemas']['FileDifference']
export type FolderGit = components['schemas']['FolderGit']
export type GitChange = components['schemas']['GitChange']
export type GitTrouble = components['schemas']['GitTrouble']

/** One file as the person's editor opens it: its text, or what stands there instead. */
export function projectFileQuery(projectId: string, path: string) {
  return queryOptions({
    queryKey: codeKeys.file(projectId, path),
    queryFn: () => unwrap(client.GET('/api/projects/{id}/code/file', {
      params: { path: { id: projectId }, query: { path } },
    })),
  })
}

/** Saves the text over the file whose digest is `base`; null makes a new file. */
export function saveProjectFile(
  projectId: string,
  save: { path: string; base: string | null; text: string },
  commandId: string,
): Promise<SaveOutcome> {
  return unwrap(client.PUT('/api/projects/{id}/code/file', {
    params: { path: { id: projectId } }, body: { ...save, command_id: commandId },
  }))
}

/** What a save showed to be on the disk. `asked` is the path it was opened by, which can be written
 * another way than the disk writes it. */
export function keepProjectFile(cache: QueryClient, projectId: string, asked: string, file: ProjectFile) {
  return writeSaved<ProjectFile>(cache, codeKeys.file(projectId, asked), () => file)
}

/** How one file differs from the last commit. */
export function fileDifferenceQuery(projectId: string, path: string) {
  return queryOptions({
    queryKey: codeKeys.difference(projectId, path),
    queryFn: () => unwrap(client.GET('/api/projects/{id}/code/difference', {
      params: { path: { id: projectId }, query: { path } },
    })),
  })
}

/** Where the project's folder stands in git, as this machine has it. */
export function folderGitQuery(projectId: string) {
  return queryOptions({
    queryKey: codeKeys.git(projectId),
    queryFn: () => unwrap(client.GET('/api/projects/{id}/code/git', { params: { path: { id: projectId } } })),
  })
}

/** Reads again what is on the page of the project's files on disk: somebody may have written there. */
export function invalidateFolder(cache: QueryClient, projectId: string): void {
  for (const part of ['file', 'difference', 'git']) {
    void cache.invalidateQueries({ queryKey: ['projects', projectId, 'code', part] })
  }
}

/** The project's file list in path order, 200 entries a page. A list that moved under its reader
 * is refused (INVENTORY_STALE) and read again from the start. */
export function codeFilesQuery(projectId: string) {
  return infiniteQueryOptions({
    queryKey: codeKeys.files(projectId),
    initialPageParam: undefined as string | undefined,
    queryFn: ({ pageParam }) => unwrap(client.GET('/api/projects/{id}/code/files', {
      params: { path: { id: projectId }, query: { limit: 200, after: pageParam } },
    })),
    getNextPageParam: page => page.next ?? undefined,
    // The first listing of a folder ends by itself; a listed one changes only when somebody asks.
    refetchInterval: query => (query.state.data?.pages.at(-1)?.state === 'indexing' ? 1_500 : false),
  })
}

// Read ahead this far by itself; a larger project continues on demand.
const READ_AHEAD = 10

/** The file list with its first pages read on by themselves; `readOn` while another of those is due. */
export function useCodeFiles(projectId: string, enabled = true) {
  const files = useInfiniteQuery({ ...codeFilesQuery(projectId), enabled })
  const { hasNextPage, isFetchingNextPage, fetchNextPage } = files
  const readOn = enabled && hasNextPage && !isFetchingNextPage && !files.isError && (files.data?.pages.length ?? 0) < READ_AHEAD
  useEffect(() => { if (readOn) void fetchNextPage() }, [readOn, fetchNextPage])
  return { ...files, readOn }
}

/** What the project's index holds for some words, best first. A question nobody waits for any more is dropped. */
export function codeSymbolsQuery(projectId: string, words: string) {
  return queryOptions({
    queryKey: codeKeys.symbols(projectId, words),
    queryFn: ({ signal }) => unwrap(client.GET('/api/projects/{id}/code/symbols', {
      params: { path: { id: projectId }, query: { query: words, limit: 30 } }, signal,
    })),
  })
}

/** Lists the project's folder again now. */
export async function refreshCodeFiles(cache: QueryClient, projectId: string): Promise<void> {
  await unwrap(client.POST('/api/projects/{id}/code/refresh', { params: { path: { id: projectId } } }))
  await cache.resetQueries({ queryKey: codeKeys.files(projectId) })
}

export function codeLinksQuery(projectId: string) {
  return queryOptions({
    queryKey: codeKeys.links(projectId),
    queryFn: () => listCodeLinks(projectId),
  })
}

export function codeServersQuery(projectId: string) {
  return queryOptions({
    queryKey: codeKeys.servers(projectId),
    queryFn: () => listServers(projectId),
    // Only a starting server changes on its own; a settled list waits for a person.
    refetchInterval: (query) => (query.state.data?.some(server => server.state.state === 'starting') ? 5_000 : false),
  })
}
export function saveUnlinkedCodeAnswer(client: QueryClient, projectId: string, linked: string) {
  return writeSaved<ProjectLink[]>(client, codeKeys.links(projectId), links => links?.filter(value => value.linked !== linked))
}

export type ProjectLink = components['schemas']['ProjectLink']

export type ServerStatus = components['schemas']['ServerStatus']

export type AddedServer = components['schemas']['AddedServer']

/** The projects whose index this one reads, by slug. */
function listCodeLinks(projectId: string): Promise<ProjectLink[]> {
  return unwrap(
    client.GET('/api/projects/{id}/code/links', { params: { path: { id: projectId } } }),
  )
}

/** Lets the project read `linkedId`'s index, one way. */
export function putCodeLink(
  projectId: string,
  linkedId: string,
  commandId: string,
): Promise<ProjectLink> {
  return unwrap(
    client.PUT('/api/projects/{id}/code/links/{linked}', {
      params: { path: { id: projectId, linked: linkedId } },
      body: { command_id: commandId },
    }),
  )
}

/** Removes the link: the project no longer reads `linkedId`'s index. */
export function removeCodeLink(
  projectId: string,
  linkedId: string,
  commandId: string,
): Promise<void> {
  return unwrapEmpty(
    client.DELETE('/api/projects/{id}/code/links/{linked}', {
      params: { path: { id: projectId, linked: linkedId }, query: { command_id: commandId } },
    }),
  )
}

/** Every catalog and added server as the project sees it. Asking does not make it active. */
function listServers(projectId: string): Promise<ServerStatus[]> {
  return unwrap(
    client.GET('/api/projects/{id}/code/servers', { params: { path: { id: projectId } } }),
  )
}

/** Switches a server off for every project, or back on. */
export function setServerOff(serverId: string, off: boolean, commandId: string): Promise<void> {
  return unwrapEmpty(
    client.PUT('/api/code/servers/{server}/off', {
      params: { path: { server: serverId } },
      body: { command_id: commandId, off },
    }),
  )
}

/** Adds a server beside the catalog, on the person's own responsibility. */
export function addServer(server: AddedServer, commandId: string): Promise<ServerStatus> {
  return unwrap(
    client.POST('/api/code/servers', { body: { ...server, command_id: commandId } }),
  )
}

/** Removes a server the person added. */
export function removeServer(serverId: string, commandId: string): Promise<void> {
  return unwrapEmpty(
    client.DELETE('/api/code/servers/{server}', {
      params: { path: { server: serverId }, query: { command_id: commandId } },
    }),
  )
}

/** One cancellable inventory page, without adding inspection reads to the editor cache. */
export function inspectionPage(id: string, signal: AbortSignal, after?: string, limit = 200) {
  return unwrap(client.GET('/api/projects/{id}/code/files', {
    signal, params: { path: { id }, query: { limit, after } },
  }))
}

/** Read one candidate with the same cancellation signal as the inventory. */
export function inspectionFile(id: string, path: string, signal: AbortSignal) {
  return unwrap(client.GET('/api/projects/{id}/code/file', {
    signal, params: { path: { id }, query: { path } },
  }))
}
