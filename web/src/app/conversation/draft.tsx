// Defer thread creation until Send so an abandoned draft leaves nothing on the daemon.

import { DesignTargets } from './design-targets'
import { designTargetsQuery, type ScreenScope } from '@/api/design-targets'
import { RolePicker } from './role-picker'
import { conversationRolesQuery } from '@/api/conversation-roles'
import { ActivityMark } from '../activity-mark'
import { sharedMessages } from '../shared-messages'
import { StartScreen } from '../start-screen'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useQuery } from '@tanstack/react-query'
import { getRouteApi, Link, useNavigate } from '@tanstack/react-router'
import { X } from 'lucide-react'
import { type ReactNode, useEffect, useMemo, useRef, useState } from 'react'
import { harnessCatalogQuery, harnessesQuery, policyOf } from '@/api/harnesses'
import { outcomeQuery, partQuery } from '@/api/design'
import type { ThreadPlanningAnchor } from '@/api/planning-context'
import { planVersionsQuery, plansQuery } from '@/api/workflows'
import { projectsQuery } from '@/api/projects'
import { agentsQuery, providersQuery, type Provider } from '@/api/aylul-profiles'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { conversationMessages } from './conversation-messages'
import { draftSession } from './draft-session'
import { useFirstSend } from './first-send'
import { AYLUL_HARNESS, CliMenu } from './cli-picker'
import { Composer } from './composer'
import { DEFAULT_HARNESS } from './conversation'
import type { ConversationDockState } from './conversation-dock'
import { DockToggle } from './dock-toggle'
import { DraftDock } from './draft-dock'
import { keepChoices, keptDraft, moveDraft, useReturnedDrafts } from './kept-drafts'
import { ProjectPicker } from './project-picker'
import { StageChip } from './stage-chip'
import { useContainerWidth } from './use-container-width'
import type { SessionView } from './use-session'

const route = getRouteApi('/projects/$projectId/new')

export function DraftRoute() {
  const { projectId } = route.useParams()
  const { plan, anchor, role, screen_id, screen_revision, workflow_id, version, task, invalidDesign } = route.useSearch()
  const design = role ? { screen_id, screen_revision, workflow_id, version, task, invalidDesign } : undefined
  const selection: ThreadPlanningAnchor | undefined = anchor === undefined ? undefined
    : anchor.startsWith('part:') ? { kind: 'part', id: anchor.slice(5) } : { kind: 'outcome', id: anchor.slice(8) }
  return <Draft initialDesign={design} projectId={projectId} planId={plan} anchor={selection} />
}

/** The home page's draft: the same one, on the project the person last worked in. */
export function HomeDraft({ projectId }: { projectId: string }) {
  return <Draft projectId={projectId} />
}

export function AgentDraftRoute() {
  const t = useMessages(conversationMessages)
  const { slug } = getRouteApi('/aylul/agents/$slug/new').useParams()
  const workspace = useQuery(agentsQuery)
  const providers = useQuery(providersQuery)
  const error = workspace.error ?? providers.error
  if (error) return <ErrorLine error={error} />
  if (workspace.data === undefined || providers.data === undefined) return <SkeletonContent label={t('loadingAgent')} layout="conversation" className="p-8" />
  const agent = workspace.data.agents.find(a => a.slug === slug)
  const provider = providers.data.find(p => p.slug === agent?.provider)
  if (agent === undefined || provider === undefined) return <p className="p-8">{t('agentNotFound')}</p>
  return <Draft projectId={workspace.data.project_id} profile={slug}
    provider={provider} defaultModel={agent.default_model} agentName={agent.name} />
}

interface DraftProps {
  projectId: string; planId?: string; profile?: string; provider?: Provider; defaultModel?: string; agentName?: string
  anchor?: ThreadPlanningAnchor
  initialDesign?: { screen_id?: string; screen_revision?: number; workflow_id?: string; version?: number; task?: number; invalidDesign?: boolean }
}

/** What a draft is about: its text belongs there and shows nowhere else. */
function placeOf({ projectId, planId, profile, anchor, initialDesign }: DraftProps): string {
  return JSON.stringify(profile === undefined ? { projectId, planId, anchor, initialDesign } : { agent: profile })
}

/** One page per place, so a draft never carries its text to another. A draft the
 * person readdresses keeps its page, and with it the images it holds. */
function Draft(props: DraftProps) {
  const place = placeOf(props)
  const returned = useReturnedDrafts(place)
  const [moving, setMoving] = useState<string | null>(null)
  const [shown, setShown] = useState({ place, returned, page: 0 })
  if (shown.place !== place || shown.returned !== returned) {
    setShown({ place, returned, page: moving === place ? shown.page : shown.page + 1 })
    setMoving(null)
  }
  return <DraftPage key={shown.page} {...props} place={place} onMove={(next) => {
    if (moveDraft(place, next)) setMoving(next)
  }} />
}

function DraftPage({ initialDesign, projectId, planId, profile, provider, defaultModel, agentName, anchor, place, onMove }: DraftProps & {
  place: string
  /** The person is about to take the draft to `next`. */
  onMove: (next: string) => void
}) {
  const t = useMessages(conversationMessages)
  const newSession = useMessages(sharedMessages)('newSession')
  const navigate = useNavigate()
  const [kept] = useState(() => keptDraft(place)?.choices)
  const [dock, setDock] = useState<ConversationDockState>({ open: false, tabs: [], active: null })
  const dockButton = useRef<HTMLButtonElement>(null)
  const row = useContainerWidth()
  const project = useQuery(projectsQuery).data?.find((p) => p.id === projectId)
  const [picked, setHarness] = useState(kept?.harness ?? DEFAULT_HARNESS)
  // AYLUL's project runs on `aylul` alone.
  const harness = profile !== undefined || project?.assistant === true ? AYLUL_HARNESS : picked
  const harnesses = useQuery(harnessesQuery)
  const info = harnesses.data?.find((h) => h.kind === harness)
  const label = info?.label ?? harness
  const catalog = useQuery({ ...harnessCatalogQuery(harness), enabled: info?.executor === true && info.available })
  const models = catalog.data?.models
  const allowed = project?.allowed_modes[harness]
  const policy = harnesses.data === undefined ? undefined : policyOf(harnesses.data, harness)
  const ready = useMemo(() => draftSession(policy, allowed, provider, defaultModel, models, info?.remembered, t),
    [policy, allowed, provider, defaultModel, models, info?.remembered, t])
  // Without the harness list no mode is offered; the composer shows why. A failed
  // refetch over a list already read keeps that list's policy.
  const session: SessionView =
    harnesses.data === undefined && harnesses.isError && !harnesses.isFetching
      ? { state: 'failed', error: harnesses.error, retry: () => void harnesses.refetch() }
      : ready
  const projectDraft = harness !== AYLUL_HARNESS
  const [pickedRole, setRole] = useState(kept?.role ?? (initialDesign ? 'ui_ux' : 'planner'))
  const role = projectDraft ? pickedRole : 'planner'
  const roles = useQuery({ ...conversationRolesQuery(projectId), enabled: projectDraft && project !== undefined })
  const meta = roles.data?.roles.find(r => r.id === role)
  const availability = meta?.harnesses.find(h => h.kind === harness && h.entry_mode === 'standalone')
  const selectedAnchor = projectDraft && role === 'planner' ? anchor : undefined
  const [editing, setEditing] = useState(false)
  const [selection, setTargets] = useState<ScreenScope[] | undefined>(kept?.targets)
  useEffect(() => keepChoices(place, { harness: picked, role: pickedRole, targets: selection }), [place, picked, pickedRole, selection])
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
  const problem = role !== 'ui_ux' ? undefined : initialDesign?.invalidDesign ? t('incompleteLink')
    : !scoped ? undefined
    : source.isPending ? t('checkingOriginal')
    : source.error ? t('cannotVerify')
    : changed ? t('revisionChanged')
    : !matches.length ? t('noMatchingScreen')
    : exact && !exact.eligible ? exact.reason ?? t('askPlannerTask')
    : !targets.length ? t('chooseScreens')
    : undefined
  const draft = useFirstSend(place, projectId, harness, role === 'planner' ? planId : undefined, profile, selectedAnchor, role, targets)
  function chooseRole(next: string) {
    if (role === next) return
    if (next !== 'planner' && (planId || anchor)) {
      if (!window.confirm(t('leavePlanner'))) return
      onMove(placeOf({ projectId }))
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
    onMove(placeOf({ projectId, anchor, initialDesign }))
    void navigate({
      to: '/projects/$projectId/new',
      params: { projectId },
      search: prev => ({ ...prev, plan: undefined }),
      replace: true,
    })
  }

  return (
    <StartScreen
      title={<>{newSession}{agentName !== undefined && <> · <bdi>{agentName}</bdi></>}</>}
      status={projectDraft && <StageChip projectId={projectId} />}
      rowRef={row.ref}
      asideOnly={projectDraft && dock.open && row.narrow}
      actions={projectDraft && <DockToggle open={dock.open} buttonRef={dockButton}
        onToggle={() => setDock(now => ({ ...now, open: !now.open }))} />}
      beside={projectDraft && <DraftDock projectId={projectId} state={dock} onStateChange={setDock}
        containerWidth={row.width} narrow={row.narrow} mockupsOnly={role !== 'planner'} onClose={() => {
          setDock(now => ({ ...now, open: false }))
          dockButton.current?.focus()
        }} />}
      above={projectDraft && role === 'ui_ux' && <>
        <DesignTargets projectId={projectId} selected={targets} onChange={setTargets} onEditing={setEditing} filters={filters} />
        {problem && <div role="status" className="px-4 py-2 text-xs">{problem}{' '}
          {exact?.built_revision != null && <span>{t('currentRevision', { revision: exact.screen.revision })} · {t('implementedRevision', { revision: exact.built_revision })} {exact.behind && `· ${t('needsUpdate')}`} </span>}
          {source.error && <button className="underline" onClick={() => void source.refetch()}>{t('retry')}</button>}
          <button className="text-primary underline" onClick={() => chooseRole('planner')}>{t('switchToPlanner')}</button>
        </div>}
      </>}
    >
      {planId && (
        <Aside>
          <span className="inline-flex max-w-full items-center gap-1.5 rounded-full border border-border bg-popover py-1 ps-3 pe-1.5 text-xs">
            <span dir="auto" className="truncate font-medium">
              {t('continuing', { title: planTitle ?? '' })}
            </span>
            <button
              type="button"
              onClick={clearPlan}
              aria-label="×"
              className="rounded-full p-0.5 text-muted-foreground transition-colors hover:bg-foreground/8 hover:text-foreground"
            >
              <X className="size-3" aria-hidden />
              <span className="sr-only">×</span>
            </button>
          </span>
        </Aside>
      )}
      {selectedAnchor !== undefined && (
        <Aside>{anchorName === undefined ? t('anchorSelected') : <>{t('anchoredAt')} <bdi>{anchorName}</bdi></>}</Aside>
      )}
      <div className="relative mx-auto max-w-176">
        {/* NYLRA rests on the box's edge; she belongs to Shadows alone. */}
        {projectDraft && <span className="pointer-events-none absolute end-10.5 bottom-full -mb-1 hidden sm:block"><ActivityMark state="idle" size={40} /></span>}
        <Composer
          agentRole={role}
          to={{ place, draft, planId: role === 'planner' ? planId : undefined, selectableModels: profile !== undefined || (models?.length ?? 0) > 0, draftModels: models }}
          harness={harness}
          harnessLabel={label}
          session={session}
          running={null}
          // The project's picker says where it runs.
          directory={projectDraft ? undefined : project?.directory}
          known={!projectDraft || (availability?.available === true && !problem && !editing)}
          lead={<>
            {projectDraft && <ProjectPicker projectId={projectId} />}
            <CliMenu harness={harness} label={label} onPick={setHarness} assistant={project?.assistant === true} />
            {projectDraft && <RolePicker projectId={projectId} role={role} roles={roles.data?.roles ?? []} harness={harness} onPick={chooseRole} />}
          </>}
          onStarted={() => {}}
          pointed={null}
          onPointed={() => {}}
        />
      </div>
      {/* Whatever loads or fails is told under the box, which stays where it is. */}
      <div className="mt-3 space-y-1 px-4 text-center text-xs text-muted-foreground">
        {projectDraft && !availability?.available && !roles.isPending && (
          <div role="status" className="flex flex-wrap items-center justify-center gap-2">
            {availability?.reason ?? t('roleUnavailable')}
            {availability?.recovery === 'settings' && <Link to="/projects/$projectId/settings" params={{ projectId }}
              search={{ setup: 'ui-ux' }} target="_blank" rel="noopener" className="text-primary underline">{t('setupDesignerTab')}</Link>}
            {availability?.recovery === 'planner' && <button className="text-primary underline" onClick={() => chooseRole('planner')}>{t('switchToPlanner')}</button>}
            <button className="text-primary underline" onClick={() => void roles.refetch()}>{t('refreshRoles')}</button>
          </div>
        )}
        {role === 'ui_ux' && <p>{t('discussScreen')}</p>}
        {catalog.isFetching && models === undefined && <p role="status">{t('readingModels', { label })}</p>}
      </div>
    </StartScreen>
  )
}

/** A line over the box saying what the first message carries besides its text. */
function Aside({ children }: { children: ReactNode }) {
  return <div className="mx-auto w-full max-w-2xl px-4 pb-2 text-sm text-muted-foreground">{children}</div>
}
