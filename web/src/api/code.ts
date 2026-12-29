import { infiniteQueryOptions, queryOptions, type QueryClient } from '@tanstack/react-query'
import { writeSaved } from './saved-answer'
import type { components } from './schema'
import { client, unwrap, unwrapEmpty } from './transport'

export const codeKeys = {
  servers: (projectId: string) => ['projects', projectId, 'code', 'servers'],
  links: (projectId: string) => ['projects', projectId, 'code', 'links'],
  files: (projectId: string) => ['projects', projectId, 'code', 'files'],
}

export type InventoryEntry = components['schemas']['InventoryEntry']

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
  })
}

/** Some lines of one file as it is now. Under the files' key: reading the folder again reads them too. */
export function sourceQuery(projectId: string, path: string, start: number, lines: number) {
  return queryOptions({
    queryKey: [...codeKeys.files(projectId), 'source', path, start, lines],
    queryFn: () => unwrap(client.GET('/api/projects/{id}/code/source', {
      params: { path: { id: projectId }, query: { path, start, lines } },
    })),
    staleTime: 0,
    retry: false,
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
