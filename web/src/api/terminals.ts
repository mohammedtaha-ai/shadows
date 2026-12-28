import { queryOptions } from '@tanstack/react-query'
import type { components } from './schema'
import { daemonOrigin } from './daemon-origin'
import { client, unwrap, unwrapEmpty } from './transport'

export type TerminalView = components['schemas']['TerminalView']

export function terminalsQuery(projectId: string) {
  return queryOptions({
    queryKey: ['project-terminals', projectId],
    queryFn: ({ signal }) => unwrap(client.GET('/api/projects/{id}/terminals', { params: { path: { id: projectId } }, signal })),
  })
}

export function openTerminal(projectId: string, cols: number, rows: number) {
  return unwrap(client.POST('/api/projects/{id}/terminals', { params: { path: { id: projectId } }, body: { cols, rows } }))
}

export function closeTerminal(projectId: string, terminal: string) {
  return unwrapEmpty(client.DELETE('/api/projects/{id}/terminals/{terminal}', { params: { path: { id: projectId, terminal } } }))
}

export function terminalSocketUrl(projectId: string, terminal: string): string {
  return `${daemonOrigin().replace(/^http/u, 'ws')}/api/projects/${encodeURIComponent(projectId)}/terminals/${encodeURIComponent(terminal)}/socket`
}
