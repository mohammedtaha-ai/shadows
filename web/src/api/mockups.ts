import { queryOptions, type QueryClient } from '@tanstack/react-query'
import type { components, paths } from './schema'
import { client, DAEMON_URL, unwrap } from './transport'

export type MockupRevision = components['schemas']['MockupRevision']
type MockupQuery = NonNullable<paths['/api/projects/{id}/mockups']['get']['parameters']['query']>
export type MockupSelection = { mockup_id: string; revision: number }

export function mockupsQuery(projectId: string, filters: MockupQuery = {}) {
  return queryOptions({
    queryKey: ['mockups', projectId, 'list', filters],
    queryFn: () => unwrap(client.GET('/api/projects/{id}/mockups', {
      params: { path: { id: projectId }, query: filters },
    })),
  })
}

export function mockupRevisionQuery(projectId: string, selection: MockupSelection | null) {
  return queryOptions({
    queryKey: ['mockups', projectId, 'revision', selection],
    enabled: selection !== null,
    queryFn: () => unwrap(client.GET('/api/projects/{id}/mockups/{mockup_id}/revisions/{revision}', {
      params: { path: { id: projectId, ...selection! } },
    })),
  })
}

/** Where one page of a revision is served: its own surface, with no origin and no network. */
export function mockupPageUrl(projectId: string, { mockup_id, revision }: MockupSelection, file: string) {
  return `${mockupRoot(projectId, { mockup_id, revision })}${file.split('/').map(encodeURIComponent).join('/')}`
}

/** One file of a revision, read by the app itself. */
export async function readMockupFile(projectId: string, selected: MockupSelection, file: string): Promise<Blob> {
  const response = await fetch(new Request(mockupPageUrl(projectId, selected, file)))
  if (!response.ok) throw new Error(`${file}: ${response.status}`)
  return response.blob()
}

export function mockupRoot(projectId: string, { mockup_id, revision }: MockupSelection) {
  return `${DAEMON_URL}/mockup/${projectId}/${mockup_id}/${revision}/`
}

/** The design a link to a Screen opens: the approved one, or the newest draft. */
export async function mockupOf(client: QueryClient, projectId: string, screenId: string): Promise<MockupSelection | null> {
  const { items } = await client.fetchQuery(mockupsQuery(projectId, { screen_id: screenId, limit: 50 }))
  return items.find(item => item.approved_at) ?? items[0] ?? null
}

export function approveMockup(projectId: string, selected: MockupRevision, commandId: string) {
  return unwrap(client.POST('/api/projects/{id}/mockups/{mockup_id}/revisions/{revision}/approve', {
    params: { path: { id: projectId, mockup_id: selected.mockup_id, revision: selected.revision } },
    body: { command_id: commandId, expected_screen_revision: selected.screen_revision },
  }))
}

export function invalidateMockups(client: QueryClient, projectId: string) {
  return client.invalidateQueries({ queryKey: ['mockups', projectId] })
}

export type DesignHandoff = components['schemas']['DesignHandoff']
export type HandoffAsk = components['schemas']['HandoffAsk']

export function handoffDesign(projectId: string, selected: MockupSelection, body: DesignHandoff) {
  return unwrap(client.POST('/api/projects/{id}/mockups/{mockup_id}/revisions/{revision}/handoff', {
    params: { path: { id: projectId, mockup_id: selected.mockup_id, revision: selected.revision } }, body,
  }))
}
