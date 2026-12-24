import { useQuery } from '@tanstack/react-query'
import { cn } from 'cn'
import { conversationRolesQuery, roleAppearance } from '@/api/conversation-roles'
import { agentSetupQuery, projectsQuery } from '@/api/projects'
import { type ProjectSettingsSearch, useChangeProjectSettings } from '@/app/navigation'
import { RoleIcon } from '../role-icon'
import { AgentSetup } from './agent-setup'
import { DesignerSettings } from './designer-settings'
import { InstructionsEditor } from './instructions-editor'
import { PlannerSwitches } from './planner-switches'
import { AgentExtensions } from './agent-extensions'
import { useMessages } from '@/i18n'
import { projectSettingsMessages } from './messages'

type Role = NonNullable<ProjectSettingsSearch['agent_role']>
type Cli = NonNullable<ProjectSettingsSearch['cli']>

export interface AgentSettingsProps {
  projectId: string
  role?: Role
  cli?: Cli
  panel?: NonNullable<ProjectSettingsSearch['panel']>
  /** The onboarding link: focus the Claude designer setup. */
  focusSetup?: boolean
}

const ROLES: { id: Role; fallback: 'rolePlanner' | 'roleDesigner' }[] = [
  { id: 'planner', fallback: 'rolePlanner' },
  { id: 'ui_ux', fallback: 'roleDesigner' },
]
const CLIS: { id: Cli; label: string }[] = [
  { id: 'claude-code', label: 'Claude Code' },
  { id: 'codex', label: 'Codex' },
]
// Used only when a role names no CLI of its own: the Planner has long worked in Claude Code and the designer in Codex.
const FALLBACK_CLI: Record<Role, Cli> = { planner: 'claude-code', ui_ux: 'codex' }

export function AgentSettings({ projectId, role = 'planner', cli, panel = 'access', focusSetup = false }: AgentSettingsProps) {
  const t = useMessages(projectSettingsMessages)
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
  const setup = useQuery({ ...agentSetupQuery(projectId), enabled: role === 'ui_ux' && !unknownRole })
  const showSetup = !unknownRole && role === 'ui_ux'
    && (chosen === 'claude-code' || (setup.data !== undefined && setup.data.status !== 'installed'))
  const instructionsOpen = panel === 'instructions'
  const onInstructions = (open: boolean) => change({ panel: open ? 'instructions' : 'access' })

  return (
    <div className="space-y-6">
      <div role="group" aria-label={t('roleGroup')} className="flex flex-wrap gap-2">
        {ROLES.map(({ id, fallback }) => {
          const look = roleAppearance(catalog, id, t(fallback))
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
      <div role="group" aria-label={t('cliGroup')} className="flex flex-wrap gap-2">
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
          {t('unknownRole')}
        </p>
      )}
      {/* Setup comes first: until the Claude agent is installed it is the next thing to do. */}
      {showSetup && (
        <AgentSetup key={projectId} projectId={projectId} focused={focusSetup} />
      )}
      {!unknownRole && project && chosen && <AgentExtensions key={`${projectId}:${chosen}:${role}`}
        projectId={projectId} cli={chosen} role={role} />}
      {!unknownRole && role === 'planner' && (
        <>
          <InstructionsEditor key={`instructions-${projectId}`} projectId={projectId} open={instructionsOpen} onOpen={onInstructions} />
          {chosen === 'claude-code' && project !== undefined && <>
            <h2 className="text-sm font-medium">{t('localLibrary')}</h2>
            <PlannerSwitches key={`planner-${projectId}`} project={project} />
          </>}
        </>
      )}
      {!unknownRole && role === 'ui_ux' && chosen === 'codex' && (
        <DesignerSettings key={`designer-${projectId}`} projectId={projectId} instructionsOpen={instructionsOpen} onInstructions={onInstructions} />
      )}
    </div>
  )
}
