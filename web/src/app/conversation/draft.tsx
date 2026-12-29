import { Rich, tr, word } from '@/i18n'
import { DesignTargets } from './design-targets'
import { intakeQuery } from '@/api/intake'
import { IntakeOffer } from '../intake/offer'
import { designTargetsQuery, type ScreenScope } from '@/api/design-targets'
import { RolePicker } from './role-picker'
import { conversationRolesQuery, roleAppearance } from '@/api/conversation-roles'
import { RoleIcon } from '../role-icon'
import { SkeletonContent } from '@/components/ui/skeleton'
// Defer thread creation until Send so an abandoned draft leaves nothing on the daemon.

import { useQuery } from '@tanstack/react-query'
import { getRouteApi, useNavigate } from '@tanstack/react-router'
import { Code2, MessageSquarePlus, X } from 'lucide-react'
import { useMemo, useState } from 'react'
import { harnessCatalogQuery, harnessesQuery, policyOf } from '@/api/harnesses'
import { outcomeQuery, partQuery } from '@/api/design'
import type { ThreadPlanningAnchor } from '@/api/planning-context'
import { planVersionsQuery, plansQuery } from '@/api/workflows'
import { projectsQuery } from '@/api/projects'
import { agentsQuery, providersQuery, type Provider } from '@/api/aylul-profiles'
import { roleModelOf, roleModelsQuery } from '@/api/role-models'
import { ErrorLine } from '../error-line'
import { forgetUnsent } from '../unsent'
import { draftSession } from './draft-session'
import { useFirstCall, useFirstSend } from './first-send'
import { AYLUL_HARNESS, CliMenu } from './cli-picker'
import { Composer } from './composer'
import { DEFAULT_HARNESS } from './conversation'
import { StageChip } from './stage-chip'
import type { SessionView } from './use-session'

const route = getRouteApi('/projects/$projectId/new')

/** Keyed by project, so a draft never carries its text to another project. */
export function DraftRoute() {
  const { projectId } = route.useParams()
  const { plan, anchor, role, screen_id, screen_revision, workflow_id, version, task, invalidDesign } = route.useSearch()
  const design = role ? { screen_id, screen_revision, workflow_id, version, task, invalidDesign } : undefined
  const selection: ThreadPlanningAnchor | undefined = anchor === undefined ? undefined
    : anchor.startsWith('part:') ? { kind: 'part', id: anchor.slice(5) } : { kind: 'outcome', id: anchor.slice(8) }
  return <Draft key={projectId + JSON.stringify(design)} initialDesign={design} projectId={projectId} planId={plan} anchor={selection} />
}

export function AgentDraftRoute() {
  const { slug } = getRouteApi('/aylul/agents/$slug/new').useParams()
  const workspace = useQuery(agentsQuery)
  const providers = useQuery(providersQuery)
  const error = workspace.error ?? providers.error
  if (error) return <ErrorLine error={error} />
  if (workspace.data === undefined || providers.data === undefined) return <SkeletonContent label={tr('conversation.loadingAgent')} layout="conversation" className="p-8" />
  const agent = workspace.data.agents.find(a => a.slug === slug)
  const provider = providers.data.find(p => p.slug === agent?.provider)
  if (agent === undefined || provider === undefined) return <p className="p-8">{tr('conversation.agentNotFound')}</p>
  return <Draft key={slug} projectId={workspace.data.project_id} profile={slug}
    provider={provider} defaultModel={agent.default_model} agentName={agent.name} />
}

function Draft({ initialDesign, projectId, planId, profile, provider, defaultModel, agentName, anchor }: {
  projectId: string; planId?: string; profile?: string; provider?: Provider; defaultModel?: string; agentName?: string
  anchor?: ThreadPlanningAnchor
  initialDesign?: { screen_id?: string; screen_revision?: number; workflow_id?: string; version?: number; task?: number; invalidDesign?: boolean }
}) {
  const navigate = useNavigate()
  const project = useQuery(projectsQuery).data?.find((p) => p.id === projectId)
  const [picked, setHarness] = useState<string | null>(null)
  const [pickedRole, setRole] = useState(initialDesign ? 'ui_ux' : 'planner')
  // AYLUL's project runs on `aylul` alone.
  const assistant = profile !== undefined || project?.assistant === true
  const intake = useQuery({ ...intakeQuery(projectId), enabled: !assistant && project !== undefined }).data
  const offered = !assistant && intake?.state === 'offered'
  const roleModels = useQuery({ ...roleModelsQuery(projectId), enabled: !assistant && project !== undefined })
  const startsOn = assistant ? null : roleModelOf(roleModels.data, pickedRole === 'planner' ? 'planner' : 'designer')
  const harness = assistant ? AYLUL_HARNESS : picked ?? startsOn?.harness ?? DEFAULT_HARNESS
  const harnesses = useQuery(harnessesQuery)
  const info = harnesses.data?.find((h) => h.kind === harness)
  const label = info?.label ?? harness
  const catalog = useQuery({ ...harnessCatalogQuery(harness), enabled: info?.executor === true && info.available })
  const models = catalog.data?.models
  const allowed = project?.allowed_modes[harness]
  const policy = harnesses.data === undefined ? undefined : policyOf(harnesses.data, harness)
  // The role's own model where one was chosen and the CLI still offers it, else the one used last.
  const starts = startsOn?.harness === harness && models?.some(model => model.id === startsOn.model) ? startsOn : info?.remembered
  const settled = assistant || !roleModels.isPending
  const ready = useMemo<SessionView>(() => settled ? draftSession(policy, allowed, provider, defaultModel, models, starts) : { state: 'connecting' },
    [settled, policy, allowed, provider, defaultModel, models, starts])
  // Without the harness list no mode is offered; the composer shows why. A failed
  // refetch over a list already read keeps that list's policy.
  const session: SessionView =
    harnesses.data === undefined && harnesses.isError && !harnesses.isFetching
      ? { state: 'failed', error: harnesses.error, retry: () => void harnesses.refetch() }
      : ready
  const projectDraft = harness !== AYLUL_HARNESS
  const role = projectDraft ? pickedRole : 'planner'
  const roles = useQuery({ ...conversationRolesQuery(projectId), enabled: projectDraft && project !== undefined })
  const meta = roles.data?.roles.find(r => r.id === role)
  const availability = meta?.harnesses.find(h => h.kind === harness && h.entry_mode === 'standalone')
  const selectedAnchor = projectDraft && role === 'planner' ? anchor : undefined
  const [editing, setEditing] = useState(false)
  const [selection, setTargets] = useState<ScreenScope[]>()
  const { screen_id, screen_revision, workflow_id, version, task } = initialDesign ?? {}
  const binding = workflow_id && version && task ? { workflow_id, version, task } : undefined
  const filters = { screen_id, ...binding }
  const scoped = role === 'ui_ux' && !!(binding || screen_id)
  const source = useQuery({ ...designTargetsQuery(projectId, filters), enabled: scoped })
  const matches = source.data?.items ?? []
  const exact = matches.length === 1 && source.data?.next == null ? matches[0] : undefined
  const changed = !!screen_id && !!exact && exact.screen.revision !== screen_revision
  const initial = exact?.eligible && !changed ? [{ screen: exact.screen, task: binding }] : []
  const targets = selection ?? initial
  const problem = role !== 'ui_ux' ? undefined : initialDesign?.invalidDesign ? tr('conversation.incompleteDesignLink')
    : !scoped ? undefined
    : source.isPending ? tr('conversation.checkingTheOriginalScreenAndTask')
    : source.error ? tr('conversation.couldNotVerifyTheDesignLink')
    : changed ? tr('conversation.screenRevisionChangedOpenTheCurrentScreen')
    : !matches.length ? tr('conversation.noMatchingScreenWasFoundForThis')
    : exact && !exact.eligible ? exact.reason ?? tr('conversation.askThePlannerForAMatchingTask')
    : !targets.length ? tr('conversation.chooseScreensForThisTaskBeforeSending')
    : undefined
  const place = `new.${profile ?? projectId}${initialDesign === undefined ? '' : JSON.stringify(initialDesign)}`
  const draft = useFirstSend(projectId, harness, role === 'planner' ? planId : undefined, profile, selectedAnchor, role, targets, () => forgetUnsent(place))
  const call = useFirstCall(projectId, harness, profile, role, targets)
  function chooseRole(next: string) {
    if (role === next) return
    if (next !== 'planner' && (planId || anchor)) {
      if (!window.confirm(tr('conversation.leaveThePlannerSelectionYourMessageWill'))) return
      void navigate({ to: '/projects/$projectId/new', params: { projectId }, search: {}, replace: true })
    }
    setEditing(false)
    setRole(next)
  }
  const part = useQuery({ ...partQuery(projectId, selectedAnchor?.id ?? ''), enabled: selectedAnchor?.kind === 'part' })
  const outcome = useQuery({ ...outcomeQuery(projectId, selectedAnchor?.id ?? ''), enabled: selectedAnchor?.kind === 'outcome' })
  const anchorName = selectedAnchor?.kind === 'part' ? part.data?.part.content.title : outcome.data?.outcome.content.title

  const planVersions = useQuery({
    ...planVersionsQuery(planId ?? ''),
    enabled: planId !== undefined,
  }).data
  const plansList = useQuery(plansQuery(projectId, true)).data
  const planTitle =
    plansList?.find((p) => p.plan_id === planId)?.title ??
    planVersions?.versions.at(-1)?.title ??
    planId

  const clearPlan = () => {
    void navigate({
      to: '/projects/$projectId/new',
      params: { projectId },
      search: prev => ({ ...prev, plan: undefined }),
      replace: true,
    })
  }

  return (
    <div className="flex h-full min-h-0 flex-col bg-background">
      <header className="flex flex-wrap items-center justify-between gap-2 border-b border-border/70 bg-background/85 px-6 py-3 backdrop-blur-xl">
        <div className="flex min-w-0 items-center gap-3">
          <div className="flex size-8 shrink-0 items-center justify-center rounded-lg border border-accent-line/35 bg-accent/15">
            {projectDraft ? <RoleIcon {...roleAppearance(roles.data, role)} size={20} /> : <Code2 aria-hidden className="size-4 text-accent-line" />}
          </div>
          <div className="min-w-0">
            <h1 className="truncate text-sm font-semibold tracking-tight text-foreground">{tr('conversation.newConversation')}</h1>
            {harness !== AYLUL_HARNESS && <StageChip projectId={projectId} />}
            <p className="truncate text-xs text-faint-foreground">
              <bdi>{agentName ?? project?.name ?? '…'}</bdi>
              {projectDraft ? ' · ' + word(meta?.label ?? role) : null}
            </p>
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-1">
          <CliMenu harness={harness} label={label} onPick={setHarness} assistant={project?.assistant === true} />
          {projectDraft && <RolePicker role={role} roles={roles.data?.roles ?? []} harness={harness} onPick={chooseRole} />}
        </div>
      </header>
      {projectDraft && role === 'ui_ux' && <>
        <DesignTargets projectId={projectId} selected={targets} onChange={setTargets} onEditing={setEditing} filters={filters} />
        {problem && <div role="status" className="px-4 py-2 text-xs">{problem}{' '}
          {exact?.built_revision != null && <span>{tr('conversation.screenNow', { revision: exact.screen.revision })} · {tr('conversation.screenBuilt', { revision: exact.built_revision })} {exact.behind && tr('conversation.needsUpdate')} </span>}
          {source.error && <button className="underline" onClick={() => void source.refetch()}>{tr('conversation.retry')}</button>}
          <button className="text-primary underline" onClick={() => chooseRole('planner')}>{tr('conversation.switchToPlanner')}</button>
        </div>}
      </>}
      {projectDraft && !availability?.available && !roles.isPending && (
        <div role="status" className="flex flex-wrap items-center gap-2 px-5 py-2 text-xs">
          {availability?.reason ?? tr('conversation.roleUnavailableRefreshToCheckThisCli')}
          {availability?.recovery === 'planner' && <button className="text-primary underline" onClick={() => chooseRole('planner')}>{tr('conversation.switchToPlanner')}</button>}
          <button className="text-primary underline" onClick={() => void roles.refetch()}>{tr('conversation.refreshRoles')}</button>
        </div>
      )}
      <div className="flex min-h-0 flex-1 flex-col items-center gap-4 overflow-auto p-4 text-center">
        {offered && intake ? <div className="my-auto w-full max-w-xl"><IntakeOffer projectId={projectId} view={intake} /></div> : <div className="surface-panel my-auto flex max-w-md flex-col items-center gap-4 rounded-2xl px-8 py-10">
          <div className="relative flex items-center justify-center">
            <div className="absolute size-16 rounded-full bg-accent-line/15 blur-xl" aria-hidden />
            <div className="relative flex size-14 items-center justify-center rounded-2xl border border-accent-line/40 bg-accent/15">
              <MessageSquarePlus aria-hidden className="size-6 text-accent-line" />
            </div>
          </div>
          <p className="text-sm text-muted-foreground">
            {role === 'ui_ux' ? tr('conversation.discussAScreenOrSelectDesignTargets') : tr('conversation.theConversationStartsWithYourFirstMessage')}
          </p>
        </div>}
      </div>
      {planId && (
        <div className="px-6 pb-2">
          <div className="mx-auto max-w-3xl">
            <div className="inline-flex max-w-full items-center gap-1.5 rounded-full border border-accent-line/40 bg-accent/15 py-1 pe-1.5 ps-3 text-xs text-secondary-foreground shadow-xs transition-all">
              <span dir="auto" className="truncate font-medium">
                {tr('conversation.continuing', { plan: planTitle })}
              </span>
              <button
                type="button"
                onClick={clearPlan}
                aria-label="×"
                className="rounded-full p-0.5 text-accent-line transition-colors hover:bg-accent/25 hover:text-foreground"
              >
                <X className="size-3" aria-hidden />
                <span className="sr-only">×</span>
              </button>
            </div>
          </div>
        </div>
      )}
      {selectedAnchor !== undefined && <div className="px-6 pb-2">
        <div className="mx-auto max-w-3xl text-sm text-muted-foreground">
          {anchorName === undefined ? tr('conversation.planningAnchorSelected') : <><Rich text="conversation.anchoredAt2" values={{ anchorName }} parts={{ bdi: <bdi /> }} /></>}
        </div>
      </div>}
      {catalog.isFetching && models === undefined && (
        <p role="status" className="mx-auto w-full max-w-3xl px-6 pb-1 text-xs text-muted-foreground">
          {tr('conversation.readingModels', { label })}
        </p>
      )}
      <Composer
        agentRole={role}
        // A plan or a place on the map is part of the first message, so such a draft starts with one.
        to={{ draft, place, call: planId === undefined && selectedAnchor === undefined ? call : undefined, planId: role === 'planner' ? planId : undefined, selectableModels: profile !== undefined || (models?.length ?? 0) > 0, draftModels: models }}
        harness={harness}
        harnessLabel={label}
        session={session}
        running={null}
        directory={project?.directory}
        known={!projectDraft || (availability?.available === true && !problem && !editing)}
        onStarted={() => {}}
        pointed={null}
        onPointed={() => {}}
      />
    </div>
  )
}
