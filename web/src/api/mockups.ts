import { queryOptions, type QueryClient } from '@tanstack/react-query'
import type { components, paths } from './schema'
import { client, unwrap } from './transport'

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

export function mockupPreviewQuery(projectId: string, selection: MockupSelection, file: string) {
  const { mockup_id, revision } = selection
  return queryOptions({
    queryKey: ['mockups', projectId, 'preview', mockup_id, revision, file],
    retry: false,
    queryFn: ({ signal }) => unwrap(client.GET('/api/projects/{id}/mockups/{mockup_id}/revisions/{revision}/preview', {
      params: { path: { id: projectId, mockup_id, revision }, query: { file } },
      parseAs: 'text', signal,
    })),
  })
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
