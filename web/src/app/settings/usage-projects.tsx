// One job: what the projects' own turns used, by project, by agent and by what the session was for.
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import { harnessesQuery } from '@/api/harnesses'
import { projectsQuery } from '@/api/projects'
import type { ProjectTurns, ProjectUsage, TurnTotals } from '@/api/usage'
import { Ltr, useMessages } from '@/i18n'
import { useMoment } from '../moment'
import { codeMessages } from './code-messages'

const compact = new Intl.NumberFormat('en', { notation: 'compact', maximumFractionDigits: 1 })
const whole = new Intl.NumberFormat('en')

export function UsageProjects({ turns }: { turns: ProjectTurns }) {
  const t = useMessages(codeMessages)
  const moment = useMoment()
  const harnesses = useQuery(harnessesQuery)
  const program = (kind: string) => harnesses.data?.find(harness => harness.kind === kind)?.label ?? kind
  return <section aria-labelledby="usage-projects" className="space-y-4">
    <div className="space-y-1">
      <h3 id="usage-projects" className="text-sm font-medium">{t('usageProjects')}</h3>
      <p className="text-xs text-muted-foreground">{t('usageSince', { time: `\u2068${moment(turns.since)}\u2069` })}</p>
    </div>
    {turns.total.turns === 0 ? <p className="text-sm">{t('noProjectUsage')}</p> : <>
      <div className="text-sm"><Totals name={t('usageAllProjects')} totals={turns.total} /></div>
      <Group id="usage-by-project" title={t('byProject')}>
        {turns.by_project.map(row => <Row key={row.project_id} name={<ProjectName project={row} />} totals={row} />)}
      </Group>
      <Group id="usage-by-agent" title={t('byAgent')}>
        {turns.by_agent.map(row => <Row key={JSON.stringify([row.harness, row.model])} totals={row}
          name={<><bdi>{program(row.harness)}</bdi>{' · '}<Ltr>{row.model}</Ltr></>} />)}
      </Group>
      <Group id="usage-by-session" title={t('bySession')}>
        {turns.by_session.map(row => <Row key={row.session} name={t(row.session)} totals={row} />)}
      </Group>
    </>}
  </section>
}

function Group({ id, title, children }: { id: string; title: string; children: ReactNode }) {
  return <section aria-labelledby={id} className="space-y-2">
    <h4 id={id} className="text-xs font-medium text-muted-foreground">{title}</h4>
    <ul className="divide-y divide-border rounded-md border border-border">{children}</ul>
  </section>
}

function Row({ name, totals }: { name: ReactNode; totals: TurnTotals }) {
  return <li className="px-3 py-2 text-sm"><Totals name={name} totals={totals} /></li>
}

/** A project removed since has no page, so its last known name stands alone. */
function ProjectName({ project }: { project: ProjectUsage }) {
  const t = useMessages(codeMessages)
  const projects = useQuery(projectsQuery)
  const live = projects.data?.find(one => one.id === project.project_id)
  if (projects.data !== undefined && live === undefined) return <><bdi>{project.name}</bdi> <span className="font-normal text-muted-foreground">{t('projectRemoved')}</span></>
  return <Link to="/projects/$projectId" params={{ projectId: project.project_id }}
    className="rounded-sm text-accent-line outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring/60"><bdi>{live?.name ?? project.name}</bdi></Link>
}

/** One group's tokens, then what they stand on: its turns, those that gave no numbers, and the account. */
function Totals({ name, totals }: { name: ReactNode; totals: TurnTotals }) {
  const t = useMessages(codeMessages)
  const { turns, unreported, on_subscription: subscribed, tokens_in: read, tokens_out: written } = totals
  const measured = unreported < turns
  const counted = (n: number, one: 'turnsOne' | 'silentOne', many: 'turnsMany' | 'silentMany') => n === 1 ? t(one) : t(many, { n: whole.format(n) })
  const parts = [
    counted(turns, 'turnsOne', 'turnsMany'),
    ...measured ? [t('usageIn', { n: whole.format(read) }), t('usageOut', { n: whole.format(written) })] : [],
    ...unreported > 0 ? [counted(unreported, 'silentOne', 'silentMany')] : [],
    subscribed === turns ? t('onSubscription') : subscribed === 0 ? t('accountUnknown') : t('partlySubscription', { n: whole.format(subscribed), rest: whole.format(turns - subscribed) }),
  ]
  return <>
    <div className="flex flex-wrap items-baseline gap-x-3">
      <span className="min-w-0 flex-1 font-medium [overflow-wrap:anywhere]">{name}</span>
      <span className="tabular-nums">{measured ? t('tokensText', { n: compact.format(read + written) }) : '–'}</span>
    </div>
    <p className="text-xs tabular-nums text-muted-foreground">{parts.join(' · ')}</p>
  </>
}
