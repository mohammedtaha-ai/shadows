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

export function mockupPreviewUrl(projectId: string, selection: MockupSelection, file: string) {
  const project = encodeURIComponent(projectId)
  const id = encodeURIComponent(selection.mockup_id)
  const url = new URL(`/api/projects/${project}/mockups/${id}/revisions/${selection.revision}/preview`, DAEMON_URL)
  url.searchParams.set('file', file)
  return url.toString()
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
