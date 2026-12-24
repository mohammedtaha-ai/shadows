import { useQuery, useQueryClient } from '@tanstack/react-query'
import { cn } from 'cn'
import { conversationRolesQuery, roleAppearance } from '@/api/conversation-roles'
import { projectsQuery, saveProjectAnswer, setAgentTools } from '@/api/projects'
import { type ProjectSettingsSearch, useChangeProjectSettings } from '@/app/navigation'
import { RoleModels } from '../role-models'
import { RoleIcon } from '../role-icon'
import { SavingSwitch } from '../saving-switch'
import { DesignerSettings } from './designer-settings'
import { InstructionsEditor } from './instructions-editor'
import { PlannerSwitches } from './planner-switches'
import { AgentExtensions } from './agent-extensions'

type Role = NonNullable<ProjectSettingsSearch['agent_role']>
type Cli = NonNullable<ProjectSettingsSearch['cli']>

export interface AgentSettingsProps {
  projectId: string
  role?: Role
  cli?: Cli
  panel?: NonNullable<ProjectSettingsSearch['panel']>
}

const ROLES: { id: Role; fallback: string }[] = [
  { id: 'planner', fallback: 'Planner' },
  { id: 'ui_ux', fallback: 'UI/UX Designer' },
]
const CLIS: { id: Cli; label: string }[] = [
  { id: 'claude-code', label: 'Claude Code' },
  { id: 'codex', label: 'Codex' },
]
// Used only when a role names no CLI of its own: the Planner has long worked in Claude Code and the designer in Codex.
const FALLBACK_CLI: Record<Role, Cli> = { planner: 'claude-code', ui_ux: 'codex' }

export function AgentSettings({ projectId, role = 'planner', cli, panel = 'access' }: AgentSettingsProps) {
  const catalog = useQuery(conversationRolesQuery(projectId)).data
  const project = useQuery(projectsQuery).data?.find(p => p.id === projectId)
  const change = useChangeProjectSettings()
  const listed = catalog?.roles.find(entry => entry.id === role)
  const entries = (id: Cli) => listed?.harnesses.filter(h => h.kind === id) ?? []
  // Settings are where a role is set up, so a CLI the role lists stays choosable
  // while Core says it cannot start there yet; the default prefers one it can.
  const supported = (id: Cli) => catalog === undefined || entries(id).length > 0
  const startable = (id: Cli) => catalog === undefined || entries(id).some(h => h.available)
  const order = [FALLBACK_CLI[role], ...CLIS.map(c => c.id)]
  const chosen: Cli | undefined = cli !== undefined && supported(cli)
    ? cli
    : order.find(startable) ?? order.find(supported)
  const unknownRole = catalog !== undefined && listed === undefined
  const client = useQueryClient()
  const full = project?.agent_tools !== 'focused'
  const instructionsOpen = panel === 'instructions'
  const onInstructions = (open: boolean) => change({ panel: open ? 'instructions' : 'access' })

  return (
    <div className="space-y-6">
      <section className="space-y-3">
        <div className="space-y-1">
          <h2 className="text-sm font-medium">Who runs on what</h2>
          <p className="text-xs text-muted-foreground">What new conversations and tasks of this project start on.</p>
        </div>
        <RoleModels projectId={projectId} />
      </section>
      <div role="group" aria-label="Agent" className="flex flex-wrap gap-2">
        {ROLES.map(({ id, fallback }) => {
          const look = roleAppearance(catalog, id, fallback)
          return (
            <button
              key={id}
              type="button"
              aria-pressed={role === id}
              onClick={() => change({ agent_role: id, cli: undefined })}
              className={cn(
                'flex items-center gap-2 rounded-lg border px-3 py-2 text-sm outline-none focus-visible:ring-3 focus-visible:ring-ring/50',
                role === id ? 'border-foreground font-medium' : 'border-border text-muted-foreground hover:text-foreground',
              )}
            >
              <RoleIcon {...look} />
              {look.label}
            </button>
          )
        })}
      </div>
      <div role="group" aria-label="Command line" className="flex flex-wrap gap-2">
        {CLIS.map(({ id, label }) => (
          <button
            key={id}
            type="button"
            aria-pressed={chosen === id}
            disabled={!supported(id)}
            title={startable(id) ? undefined : entries(id).find(h => h.reason)?.reason ?? undefined}
            onClick={() => change({ cli: id })}
            className={cn(
              'rounded-md border px-3 py-1 text-xs outline-none focus-visible:ring-3 focus-visible:ring-ring/50 disabled:opacity-50',
              chosen === id ? 'border-foreground font-medium' : 'border-border text-muted-foreground hover:text-foreground',
            )}
          >
            {label}
          </button>
        ))}
      </div>
      {unknownRole && (
        <p role="status" className="text-sm text-muted-foreground">
          Core does not list this agent for the project, so nothing can be changed here.
        </p>
      )}
      {project && (
        <SavingSwitch
          name="Agents keep everything their CLI comes with"
          description={full
            ? 'The Planner, the designer and the executors have all of Claude Code’s or Codex’s tools, web search and skills; the Planner and the designer also have your own plugins and MCP servers. Turn this off to hold them to the list below.'
            : 'Agents have only Shadows’ tools and what you switch on below. A new conversation picks up the change.'}
          enabled={full}
          request={{ project: project.id, setting: 'agent_tools' }}
          send={(enabled, commandId) => setAgentTools(project.id, commandId, enabled ? 'full' : 'focused')}
          onSaved={saved => saveProjectAnswer(client, saved, 'agent_tools')}
        />
      )}
      {!unknownRole && project && chosen && !full && <AgentExtensions key={`${projectId}:${chosen}:${role}`}
        projectId={projectId} cli={chosen} role={role} />}
      {!unknownRole && role === 'planner' && (
        <>
          <InstructionsEditor key={`instructions-${projectId}`} projectId={projectId} open={instructionsOpen} onOpen={onInstructions} />
          {chosen === 'claude-code' && project !== undefined && <>
            <h2 className="text-sm font-medium">Local library</h2>
            <PlannerSwitches key={`planner-${projectId}`} project={project} />
          </>}
        </>
      )}
      {!unknownRole && role === 'ui_ux' && (
        <DesignerSettings key={`designer-${projectId}`} projectId={projectId} instructionsOpen={instructionsOpen} onInstructions={onInstructions} />
      )}
    </div>
  )
}
