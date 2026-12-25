// One job: what a repository's own settings, Claude Code's and Git's, would start or allow, and the person's answer to it.
import { queryOptions, type QueryClient } from '@tanstack/react-query'
import { writeSaved } from './saved-answer'
import type { components } from './schema'
import { standingPermissionsQuery } from './standing-permissions'
import { client, unwrap } from './transport'

export type SettingsProblem = components['schemas']['SettingsProblem']
export type SettingsItem = components['schemas']['SettingsItem']
export type SettingsFile = components['schemas']['SettingsFile']
/** `digest` names all of it, and is absent when a file could not be judged: that one has to be mended first. */
export type RepositorySettings = components['schemas']['RepositorySettings']
/** The programs the folder's own Git settings name, with a digest and an answer of their own. */
export type GitPrograms = components['schemas']['GitPrograms']

export function repositorySettingsQuery(projectId: string) {
  return queryOptions({
    queryKey: ['repository-settings', projectId],
    queryFn: () => unwrap(client.GET('/api/projects/{id}/repository-settings', { params: { path: { id: projectId } } })),
    retry: false,
  })
}

/** Whether sessions open without them and the person has not said yes or no. */
export function settingsWait({ files, accepted, refused }: RepositorySettings): boolean {
  return files.length > 0 && !accepted && !refused
}

/** Whether no work starts in the folder. A no keeps it waiting: Git has no way around its own settings. */
export function gitWaits({ git }: RepositorySettings): boolean {
  return git.files.length > 0 && !git.accepted
}

/** `digest`, of either question, is what the person was shown: Core refuses the answer when the files are others by now. */
export function answerRepositorySettings(projectId: string, commandId: string, digest: string, refuse: boolean): Promise<RepositorySettings> {
  const body = { command_id: commandId, digest, refuse }
  return unwrap(client.PUT('/api/projects/{id}/repository-settings', { params: { path: { id: projectId } }, body }))
}

/** What these settings allow is in the list of standing permissions once they are accepted. */
export async function saveRepositorySettingsAnswer(client: QueryClient, projectId: string, saved: RepositorySettings): Promise<void> {
  await writeSaved(client, repositorySettingsQuery(projectId).queryKey, saved)
  void client.invalidateQueries(standingPermissionsQuery)
}
