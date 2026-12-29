import { Rich, formatDate, tr } from '@/i18n'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useRef, useState } from 'react'
import { type Attempt, attemptFor } from '@/api/command-id'
import { ApiError } from '@/api/error'
import {
  type ExternalConnection, type IssuedConnection, connectionsQuery, issueConnection,
  revokeConnection, saveConnectionAnswer, updateConnectionProjects,
} from '@/api/external-connections'
import { type Project, projectsQuery } from '@/api/projects'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { CopyButton } from '../../copy-button'
import { ErrorLine } from '../../error-line'
import { type HookClient, type HookPlatform, hookSetup } from './external-hooks'

export function ExternalAgentsSection() {
  const queryClient = useQueryClient()
  const projects = useQuery(projectsQuery)
  const connections = useQuery(connectionsQuery)
  const [name, setName] = useState('')
  const [selected, setSelected] = useState<string[]>([])
  const [issued, setIssued] = useState<IssuedConnection>()
  const pending = useRef<Attempt | null>(null)
  const available = projects.data?.filter(project => !project.assistant)
  const projectIds = selected.filter(id => available?.some(project => project.id === id)).sort()
  const canCreate = name.trim().length > 0 && projectIds.length > 0 && !issued
  const connect = useMutation({
    mutationFn: ({ name, projectIds, commandId }: {
      name: string; projectIds: string[]; commandId: string
    }) => issueConnection(name, projectIds, commandId),
    gcTime: 0,
    onSuccess: answer => {
      pending.current = null
      setIssued(answer)
      void queryClient.invalidateQueries(connectionsQuery)
    },
  })
  const closeSetup = () => {
    setIssued(undefined)
    setName('')
    setSelected([])
    connect.reset()
  }

  return (
    <div className="space-y-6">
      <form aria-label={tr('settings.createExternalConnection')} className="space-y-3" onSubmit={event => {
        event.preventDefault()
        if (!canCreate || connect.isPending) return
        const request = { name: name.trim(), projectIds }
        pending.current = attemptFor(pending.current, request)
        connect.mutate({ ...request, commandId: pending.current.commandId })
      }}>
        <p className="text-sm text-muted-foreground">
          {tr('settings.connectAnMcpClientEachConnectionCan')}
        </p>
        <label className="block space-y-1 text-sm font-medium">
          <span>{tr('settings.connectionName')}</span>
          <Input type="text" value={name} onChange={event => setName(event.currentTarget.value)}
            placeholder={tr('settings.eGLaptopCodex')} disabled={connect.isPending || issued !== undefined} />
        </label>
        {projects.isError && <ErrorLine error={projects.error} />}
        {projects.isPending && <p role="status" className="text-sm text-muted-foreground">{tr('settings.loadingProjects')}</p>}
        {available && <ProjectChoices projects={available} selected={selected} onChange={setSelected}
          disabled={connect.isPending || issued !== undefined} />}
        <Button type="submit" size="sm" disabled={!canCreate || connect.isPending}>
          {connect.isPending ? tr('settings.creating') : tr('settings.createConnection')}
        </Button>
        {connect.isError && <ErrorLine error={connect.error} />}
      </form>
      {issued && <ConnectionSetup issued={issued} close={closeSetup} />}
      <section aria-label={tr('settings.connections')} className="space-y-2">
        <h3 className="text-sm font-medium">{tr('settings.connections')}</h3>
        {connections.isPending && <p role="status" className="text-sm text-muted-foreground">{tr('settings.loadingConnections')}</p>}
        {connections.isError && <ErrorLine error={connections.error} />}
        {connections.data?.length === 0 && <p className="text-sm text-muted-foreground">{tr('settings.noConnectionsYet')}</p>}
        <ul className="divide-y divide-border rounded-md border border-border empty:hidden">
          {connections.data?.map(connection => (
            <ConnectionRow key={connection.id} connection={connection} projects={available}
              onRevoked={() => {
                if (issued?.connection.id === connection.id) closeSetup()
              }} />
          ))}
        </ul>
      </section>
    </div>
  )
}

function ProjectChoices({ projects, selected, onChange, disabled }: {
  projects: Project[]
  selected: string[]
  onChange: (ids: string[]) => void
  disabled: boolean
}) {
  return <fieldset className="space-y-2" disabled={disabled}>
    <legend className="mb-2 text-sm font-medium">{tr('settings.allowedProjects')}</legend>
    {projects.length === 0 && <p className="text-sm text-muted-foreground">{tr('settings.noProjectsAvailable')}</p>}
    {projects.map(project => (
      <label key={project.id} className="flex items-center gap-2 text-sm">
        <input type="checkbox" checked={selected.includes(project.id)} onChange={event => {
          onChange(event.currentTarget.checked
            ? [...selected, project.id]
            : selected.filter(id => id !== project.id))
        }} />
        <span dir="auto">{project.name}</span>
        <span className="text-xs text-muted-foreground">({project.slug})</span>
      </label>
    ))}
  </fieldset>
}

function ConnectionSetup({ issued, close }: { issued: IssuedConnection; close: () => void }) {
  const [client, setClient] = useState('general')
  return (
    <section aria-label={tr('settings.connectionSetup')} className="space-y-3 rounded-lg border border-accent-line bg-accent-softer p-3">
      {issued.token ? <>
        <label className="flex items-center gap-2 text-sm">
          {tr('settings.client')}
          <select value={client} onChange={event => setClient(event.currentTarget.value)}
            className="rounded border border-border bg-background px-2 py-1">
            <option value="general">{tr('settings.generalSetup')}</option>
            <option value="codex">{tr('settings.codex')}</option>
            <option value="claude">{tr('settings.claudeCode')}</option>
          </select>
        </label>
        {client === 'general' && <>
          <p className="text-xs text-muted-foreground">
            <Rich text="settings.addAServerNamedShadowsInYour" parts={{ code: <code />, code2: <code />, code3: <code /> }} />
          </p>
          <CopyLine label={tr('settings.mcpUrl')} value={issued.mcp_url} />
          <CopyLine label={tr('settings.token')} value={issued.token} />
        </>}
        {client === 'codex' && <>
          <p className="text-xs text-muted-foreground">
            <Rich text="settings.setShadowsTokenInTheEnvironmentThat" parts={{ code: <code /> }} />
          </p>
          <CopyLine label={tr('settings.token')} value={issued.token} />
          <CopyLine label={tr('settings.codexCommand')}
            value={`codex mcp add shadows --url "${issued.mcp_url}" --bearer-token-env-var SHADOWS_TOKEN`} />
        </>}
        {client === 'claude' && <CopyLine label={tr('settings.claudeCodeCommand')}
          value={`claude mcp add --transport http --scope user shadows "${issued.mcp_url}" --header "Authorization: Bearer ${issued.token}"`} />}
        <p className="text-xs text-muted-foreground">{tr('settings.copyTheDetailsNowTheTokenIs')}</p>
      </> : <p className="text-sm text-muted-foreground">
        {tr('settings.thisConnectionWasAlreadyCreatedRevokeIt')}
      </p>}
      <Button type="button" variant="secondary" size="sm" onClick={close}>{tr('settings.done')}</Button>
    </section>
  )
}

function CopyLine({ label, value }: { label: string; value: string }) {
  return <div className="space-y-1">
    <p className="text-xs font-medium">{label}</p>
    <div className="flex items-start gap-2">
      <pre className="min-w-0 flex-1 overflow-auto rounded bg-background px-2 py-1.5 text-xs">{value}</pre>
      <CopyButton text={value} size="sm" />
    </div>
  </div>
}

function ConnectionRow({ connection, projects, onRevoked }: {
  connection: ExternalConnection
  projects: Project[] | undefined
  onRevoked: () => void
}) {
  const queryClient = useQueryClient()
  const [edit, setEdit] = useState<{ revision: number; selected: string[] }>()
  const [hooks, setHooks] = useState(false)
  const pending = useRef<Attempt | null>(null)
  const revoke = useMutation({
    mutationFn: (commandId: string) => revokeConnection(connection.id, commandId),
    onSuccess: async revoked => {
      pending.current = null
      await saveConnectionAnswer(queryClient, revoked)
      onRevoked()
    },
  })
  const connected = formatDate(new Date(connection.created_at), { dateStyle: 'medium', timeStyle: 'short' })
  return <li className="space-y-1 px-3 py-2">
    <div className="flex items-center gap-3 text-sm">
      <div className="min-w-0 flex-1">
        <p className="break-words font-medium" dir="auto">{connection.name ?? tr('settings.unnamedConnection')}</p>
        <p className="text-xs text-muted-foreground">{tr('settings.created', { connected })}</p>
        <p className="break-words text-xs text-muted-foreground">
          {connection.project_ids.map(id => projects?.find(project => project.id === id)?.name
            ?? (projects ? tr('settings.removedProject') : id)).join(', ') || tr('settings.noProjectsAllowed')}
        </p>
      </div>
      {connection.revoked_at ? <span className="text-xs text-muted-foreground">{tr('settings.revoked')}</span> :
        <div className="flex shrink-0 flex-wrap gap-1">
          <Button type="button" size="sm" variant="ghost" aria-expanded={hooks}
            disabled={!projects || !!edit || revoke.isPending} onClick={() => setHooks(open => !open)}>
            {tr('settings.waitHooks')}
          </Button>
          <Button type="button" size="sm" variant="ghost" disabled={!projects || !!edit || revoke.isPending}
            onClick={() => setEdit({ revision: connection.project_revision, selected: connection.project_ids })}>
            {tr('settings.editProjects')}
          </Button>
          <Button type="button" size="sm" variant="ghost" disabled={!!edit || revoke.isPending}
            aria-label={tr('settings.revokeConnection', { connectionId: connection.id })} onClick={() => {
              pending.current = attemptFor(pending.current, { revoke: connection.id })
              revoke.mutate(pending.current.commandId)
            }}>{tr('settings.revoke')}</Button>
        </div>}
    </div>
    {revoke.isError && <ErrorLine error={revoke.error} />}
    {hooks && projects && !connection.revoked_at &&
      <WaitHooks connection={connection} projects={projects} />}
    {edit && projects && !connection.revoked_at &&
      <ConnectionProjects id={connection.id} initial={edit} projects={projects}
        close={() => setEdit(undefined)} />}
  </li>
}

function ConnectionProjects({ id, initial, projects, close }: {
  id: string
  initial: { revision: number; selected: string[] }
  projects: Project[]
  close: () => void
}) {
  const queryClient = useQueryClient()
  const [selected, setSelected] = useState(initial.selected)
  const pending = useRef<Attempt | null>(null)
  const save = useMutation({
    mutationFn: ({ projectIds, commandId }: { projectIds: string[]; commandId: string }) =>
      updateConnectionProjects(id, initial.revision, projectIds, commandId),
    onSuccess: async saved => {
      await saveConnectionAnswer(queryClient, saved)
      close()
    },
    onError: error => {
      if (error instanceof ApiError && error.problem.kind === 'daemon' && error.problem.status === 409) {
        void queryClient.invalidateQueries(connectionsQuery)
      }
    },
  })
  const stale = save.error instanceof ApiError && save.error.problem.kind === 'daemon'
    && save.error.problem.code === 'REVISION_CONFLICT'

  return <form aria-label={tr('settings.editAllowedProjects')} className="space-y-2 py-2" onSubmit={event => {
    event.preventDefault()
    if (save.isPending || stale) return
    const projectIds = selected.filter(id => projects.some(project => project.id === id)).sort()
    pending.current = attemptFor(pending.current, { revision: initial.revision, projectIds })
    save.mutate({ projectIds, commandId: pending.current.commandId })
  }}>
    <ProjectChoices projects={projects} selected={selected} onChange={setSelected}
      disabled={save.isPending || stale} />
    {save.isError && <ErrorLine error={save.error} />}
    {stale && <p className="text-xs text-muted-foreground">{tr('settings.closeAndReopenTheEditorToUse')}</p>}
    <div className="flex gap-2">
      <Button type="submit" size="sm" disabled={save.isPending || stale}>
        {save.isPending ? tr('settings.saving') : tr('settings.saveProjects')}
      </Button>
      <Button type="button" size="sm" variant="secondary" disabled={save.isPending} onClick={close}>{tr('settings.cancel')}</Button>
    </div>
  </form>
}

function WaitHooks({ connection, projects }: { connection: ExternalConnection; projects: Project[] }) {
  const allowed = connection.project_ids.flatMap(id => projects.find(project => project.id === id) ?? [])
  const [projectId, setProjectId] = useState(allowed[0]?.id ?? '')
  const [client, setClient] = useState<HookClient>('claude')
  const [platform, setPlatform] = useState<HookPlatform>(
    () => /Windows/i.test(navigator.userAgent) ? 'windows' : 'unix')
  const project = allowed.find(candidate => candidate.id === projectId)
  const directory = project?.directory
  const setup = project && directory
    ? hookSetup({ client, platform, waitUrl: connection.wait_url, projectId: project.id, directory })
    : undefined
  return <section aria-label={tr('settings.waitHooks')} className="space-y-3 rounded-lg border border-accent-line bg-accent-softer p-3">
    <div className="flex flex-wrap gap-3 text-sm">
      <label className="flex items-center gap-2">
        {tr('settings.project')}
        <select value={projectId} onChange={event => setProjectId(event.currentTarget.value)}
          className="rounded border border-border bg-background px-2 py-1">
          {allowed.map(candidate => <option key={candidate.id} value={candidate.id}>{candidate.name}</option>)}
        </select>
      </label>
      <label className="flex items-center gap-2">
        {tr('settings.client')}
        <select value={client} onChange={event => setClient(event.currentTarget.value as HookClient)}
          className="rounded border border-border bg-background px-2 py-1">
          <option value="claude">{tr('settings.claudeCode')}</option>
          <option value="codex">{tr('settings.codexDesktopApp')}</option>
        </select>
      </label>
      <label className="flex items-center gap-2">
        {tr('settings.platform')}
        <select value={platform} onChange={event => setPlatform(event.currentTarget.value as HookPlatform)}
          className="rounded border border-border bg-background px-2 py-1">
          <option value="windows">{tr('settings.windows')}</option>
          <option value="unix">{tr('settings.macosAndLinux')}</option>
        </select>
      </label>
    </div>
    {allowed.length === 0 && <p className="text-sm text-muted-foreground">{tr('settings.thisConnectionHasNoProjects')}</p>}
    {project && !directory && <p className="text-sm text-muted-foreground">{tr('settings.thisProjectHasNoFolderRecorded')}</p>}
    {setup && <>
      <CopyLine label={tr('settings.waitAddress')} value={connection.wait_url} />
      <CopyLine label={tr('settings.scriptSaveAs', { scriptPath: setup.scriptPath })} value={setup.script} />
      <CopyLine label={tr('settings.hookEntryAddTo', { entryPath: setup.entryPath })} value={setup.entry} />
      <p className="text-xs text-muted-foreground">
        <Rich text="settings.filesHoldNoToken" parts={{ code: <code /> }} />
        {platform === 'unix' && ` ${tr('settings.scriptNeeds')}`}
      </p>
    </>}
  </section>
}
