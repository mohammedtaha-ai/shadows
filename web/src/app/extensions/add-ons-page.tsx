// One job: the ready add-ons Shadows ships, switched on for each role of one project.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { getRouteApi, Link, useNavigate } from '@tanstack/react-router'
import { cn } from 'cn'
import { ArrowUpRight, Hand, HardDriveDownload } from 'lucide-react'
import { useRef } from 'react'
import { addOnsQuery, saveAddOnAnswer, setAddOn, type AddOn, type AddOnRole } from '@/api/add-ons'
import { attemptFor, type Attempt } from '@/api/command-id'
import { environmentQuery } from '@/api/environment'
import { projectsQuery, type Project } from '@/api/projects'
import { SkeletonContent } from '@/components/ui/skeleton'
import { CopyButton } from '../copy-button'
import { useCoreWords } from '../core-words'
import { ErrorLine } from '../error-line'
import { ReadLine } from '../read-line'
import { useMessages } from '@/i18n'
import { extensionMessages } from './messages'
import { TriedLine } from './tried-line'

const route = getRouteApi('/extensions/add-ons')
const ROLES = { planner: 'forPlanner', designer: 'forDesigner', executor: 'forExecutors', aylul: 'forAylul' } as const satisfies Record<AddOnRole, string>

export function AddOnsPage() {
  const t = useMessages(extensionMessages)
  const { project: asked } = route.useSearch()
  const projects = useQuery(projectsQuery)
  const navigate = useNavigate()
  const project = projects.data?.find(p => p.id === asked) ?? projects.data?.find(p => !p.assistant) ?? projects.data?.[0]
  return (
    <div className="h-full flex-1 overflow-y-auto">
      <div className="mx-auto max-w-3xl space-y-6 px-4 py-6 sm:px-8 sm:py-8">
        <header className="space-y-3">
          <div className="space-y-1">
            <h1 className="text-xl font-semibold tracking-tight">{t('addOnsTitle')}</h1>
            <p className="text-sm text-muted-foreground">{t('addOnsAbout')}</p>
          </div>
          {project !== undefined && (
            <label className="flex items-center gap-2 text-sm">{t('addOnsFor')}
              <select aria-label={t('project')} value={project.id}
                onChange={event => void navigate({ to: '/extensions/add-ons', search: { project: event.target.value }, replace: true })}
                className="h-8 max-w-72 rounded-lg border border-input bg-input-background px-2 text-sm outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50"
              >{projects.data?.map(p => <option key={p.id} value={p.id}>{p.name}</option>)}</select>
            </label>
          )}
        </header>
        <ReadLine read={projects} />
        {projects.data !== undefined && project === undefined && <p className="text-sm text-muted-foreground">{t('createFirst')}</p>}
        {project !== undefined && <AddOns key={project.id} project={project} />}
      </div>
    </div>
  )
}

function AddOns({ project }: { project: Project }) {
  const t = useMessages(extensionMessages)
  const addOns = useQuery(addOnsQuery(project.id))
  if (addOns.isPending) return <SkeletonContent label={t('readingAddOns')} layout="detail" />
  if (addOns.data === undefined) return <ReadLine read={addOns} />
  return (<>
    <ReadLine read={addOns} />
    <ul className="space-y-3">
      {addOns.data.add_ons.map(addOn => <Card key={addOn.id} project={project} addOn={addOn} roles={addOns.data.roles} />)}
    </ul>
  </>)
}

function Card({ project, addOn: given, roles }: { project: Project; addOn: AddOn; roles: readonly AddOnRole[] }) {
  const t = useMessages(extensionMessages)
  const addOn = useCoreWords().addOn(given)
  const cache = useQueryClient()
  const attempt = useRef<Attempt | null>(null)
  const environment = useQuery({ ...environmentQuery(project.id), enabled: addOn.secrets.length > 0 })
  const save = useMutation({
    retry: false,
    mutationFn: (next: { roles: AddOnRole[]; settings: Record<string, boolean> }) => {
      attempt.current = attemptFor(attempt.current, { id: addOn.id, ...next })
      return setAddOn(project.id, addOn.id, attempt.current.commandId, next.roles, next.settings)
    },
    onSuccess: async saved => { attempt.current = null; await saveAddOnAnswer(cache, project.id, saved) },
  })
  const settings = Object.fromEntries(addOn.settings.map(setting => [setting.id, setting.on]))
  const shown = save.isPending ? save.variables : { roles: addOn.roles, settings }
  const on = shown.roles.length > 0
  return (
    <li className="surface-panel space-y-3 rounded-xl p-4" aria-label={addOn.name}>
      <div className="space-y-1">
        <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
          <h2 className="text-sm font-medium">{addOn.name}</h2>
          <a href={addOn.source} target="_blank" rel="noreferrer" className="inline-flex items-center gap-0.5 text-xs text-muted-foreground underline-offset-4 hover:underline">
            {addOn.license}<ArrowUpRight role="img" aria-label={t('sourceNewTab')} className="size-3" /></a>
          {addOn.installs_on_machine && <span className="inline-flex items-center gap-1 rounded-full bg-muted px-2 py-0.5 text-xs text-muted-foreground"><HardDriveDownload aria-hidden className="size-3" />{t('installsHere')}</span>}
          {addOn.asks && <span className="inline-flex items-center gap-1 rounded-full bg-muted px-2 py-0.5 text-xs text-muted-foreground"><Hand aria-hidden className="size-3" />{t('asksEachUse')}</span>}
        </div>
        <p dir="auto" className="text-start text-xs text-muted-foreground">{addOn.gives}</p>
        {/* An add-on is a server of its makers', with no check of its own to run. */}
        <TriedLine tried={null} />
      </div>
      <div className="flex flex-wrap items-center gap-x-5 gap-y-2">
        {roles.map(role => (
          <label key={role} className="flex items-center gap-2 text-sm">
            <input type="checkbox" role="switch" aria-label={t('addOnFor', { name: addOn.name, role: t(ROLES[role]) })} disabled={save.isPending}
              checked={shown.roles.includes(role)} onChange={event => save.mutate({ settings,
                roles: event.target.checked ? [...addOn.roles, role] : addOn.roles.filter(held => held !== role) })} />
            <span className={cn(!addOn.suits.includes(role) && !shown.roles.includes(role) && 'text-muted-foreground')}
              title={addOn.suits.includes(role) ? undefined : t('anotherRole')}>{t(ROLES[role])}</span>
          </label>
        ))}
        {on && addOn.settings.map(setting => (
          <label key={setting.id} className="ms-auto flex items-center gap-2 text-xs text-muted-foreground">
            <input type="checkbox" disabled={save.isPending} checked={shown.settings[setting.id] ?? setting.on}
              onChange={event => save.mutate({ roles: addOn.roles, settings: { ...settings, [setting.id]: event.target.checked } })} />
            {setting.label}
          </label>
        ))}
      </div>
      {save.error && <ErrorLine error={save.error} />}
      {addOn.missing.map(need => (
        <div key={need.program} className={cn('space-y-1 rounded-lg border border-border p-2.5 text-xs', on && 'border-warning')}>
          <p>{t('computerLacks', { program: need.program })}{on && ` ${t('untilInstalled')}`}</p>
          <div className="flex items-center gap-2" dir="ltr">
            <code className="min-w-0 flex-1 break-all font-mono text-muted-foreground">{need.install}</code>
            <CopyButton text={need.install} size="icon-xs" />
          </div>
        </div>
      ))}
      {on && addOn.secrets.length > 0 && <ReadLine narrow read={environment} unread={t('secretsUnread')} />}
      {on && environment.data !== undefined && addOn.secrets.map(secret => {
        const set = environment.data.secrets.some(held => held.name === secret.name)
        return <p key={secret.name} className="text-xs text-muted-foreground">
          {set ? t('secretIsSet', { name: secret.name }) : <>{t('secretNotSet', { name: secret.name })} <bdi>{secret.about}</bdi>{' '}
            <Link to="/projects/$projectId/settings" params={{ projectId: project.id }} search={{ section: 'environment' }} className="text-primary underline-offset-4 hover:underline">{t('setInEnvironment')}</Link></>}
        </p>
      })}
      {on && <p className="truncate font-mono text-xs text-faint-foreground" dir="ltr" title={addOn.command}>{addOn.command}</p>}
    </li>
  )
}
