// One job: every permission that is not asked about again, where it holds and since when, with taking one back.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { type ReactNode, useRef, useState } from 'react'
import { agentsQuery } from '@/api/aylul-profiles'
import { type Attempt, attemptFor } from '@/api/command-id'
import { projectsQuery } from '@/api/projects'
import { type StandingPermission, type UnreadPermissions, standingPermissionsQuery, withdrawPermission } from '@/api/standing-permissions'
import { useOptionWords } from '@/app/conversation/permission-words'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { Ltr, useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { useMoment } from '../moment'
import { lastingMessages } from './lasting-messages'

const SCOPES = [
  { scope: 'project', title: 'inProjects', note: 'projectsNote' },
  { scope: 'agent', title: 'ofAgents', note: 'agentsNote' },
  { scope: 'session', title: 'inSessions', note: 'sessionsNote' },
] as const satisfies readonly { scope: StandingPermission['scope']; title: string; note: string }[]

/** Claude Code's commonest rules in plain words; one this page does not know stands as it is written. */
const RULES = [
  { rule: /^(?:Bash|PowerShell)\((?<what>.+?)(?::\*| \*)\)$/, say: 'commands' },
  { rule: /^(?:Bash|PowerShell)\((?<what>[^*]+)\)$/, say: 'command' },
  { rule: /^WebFetch\(domain:(?<what>[^*]+)\)$/, say: 'pages' },
  { rule: /^WebSearch$/, say: 'search' },
  { rule: /^mcp__(?<what>[^*]+)$/, say: 'tool' },
] as const

type Owner = Pick<UnreadPermissions, 'project_id' | 'agent'>

/** All of them, or only what holds in one project. */
export function LastingPermissions({ projectId }: { projectId?: string }) {
  const t = useMessages(lastingMessages)
  const list = useQuery(standingPermissionsQuery)
  const projects = useQuery(projectsQuery)
  const here = (one: Owner) => projectId === undefined || one.project_id === projectId
  const permissions = list.data?.permissions.filter(here) ?? []
  const unread = list.data?.unread.filter(here) ?? []
  const agents = useQuery({ ...agentsQuery, enabled: [...permissions, ...unread].some(one => one.agent) })
  const said = useRef<HTMLParagraphElement>(null)
  const [done, setDone] = useState<'withdrawnRule' | 'withdrawnAnswer'>()
  const nameOf = ({ agent, project_id: project }: Owner) => agent
    ? agents.data?.agents.find(one => one.slug === agent)?.name ?? agent
    : projects.data?.find(one => one.id === project)?.name ?? project ?? ''

  return (
    <div className="space-y-6">
      <div className="space-y-1">
        <p className="text-sm text-muted-foreground">{t('about')}</p>
        <p className="text-xs text-muted-foreground">{t('notHere')} {t('ages')}</p>
      </div>
      {/* The row that was pressed goes, so the keyboard goes to what it did. */}
      <p ref={said} role="status" tabIndex={-1} className="text-sm outline-none empty:sr-only">{done && t(done)}</p>
      {list.error !== null && <ErrorLine error={list.error} onRetry={list.isFetching ? undefined : () => void list.refetch()} />}
      {list.isPending && <SkeletonContent label={t('loading')} />}
      {unread.map(one => (
        <div key={one.folder} role="alert" className="space-y-1 rounded-lg border border-warning/40 px-3 py-2 text-sm">
          <p>{t('unread', { where: `\u2068${nameOf(one)}\u2069` })} {t(one.problem)}</p>
          <p className="text-xs [overflow-wrap:anywhere] text-muted-foreground"><Ltr>{one.folder}</Ltr></p>
        </div>
      ))}
      {list.data !== undefined && permissions.length === 0 && unread.length === 0 &&
        <p className="text-sm text-muted-foreground">{t(projectId === undefined ? 'none' : 'noneHere')}</p>}
      {SCOPES.map(({ scope, title, note }) => {
        const held = permissions.filter(one => one.scope === scope)
        return held.length > 0 && (
          <section key={scope} aria-labelledby={`lasting-${scope}`} className="space-y-2">
            <div>
              <h3 id={`lasting-${scope}`} className="text-sm font-medium">{t(scope === 'project' && projectId !== undefined ? 'inProject' : title)}</h3>
              <p className="text-xs text-muted-foreground">{t(note)}</p>
            </div>
            <ul className="divide-y divide-border rounded-md border border-border">
              {held.map(one => <Row key={one.id} permission={one} owner={projectId === undefined ? nameOf(one) : undefined} onWithdrawn={() => {
                setDone(one.allows === 'answer' ? 'withdrawnAnswer' : 'withdrawnRule')
                said.current?.focus()
              }} />)}
            </ul>
          </section>
        )
      })}
    </div>
  )
}

function Row({ permission, owner, onWithdrawn }: { permission: StandingPermission; owner?: string; onWithdrawn: () => void }) {
  const t = useMessages(lastingMessages)
  const moment = useMoment()
  const words = useWords(permission)
  const client = useQueryClient()
  const attempt = useRef<Attempt | null>(null)
  const withdraw = useMutation({
    mutationFn: (commandId: string) => withdrawPermission(permission.id, commandId),
    retry: false,
    onSuccess: async () => {
      attempt.current = null
      onWithdrawn()
      await client.invalidateQueries(standingPermissionsQuery)
    },
  })
  return (
    <li className="space-y-1 px-3 py-2 text-sm">
      <div className="flex flex-wrap items-start gap-x-3 gap-y-1">
        <div className="min-w-0 flex-1 space-y-0.5">
          <p className="font-medium [overflow-wrap:anywhere]">{words.text}</p>
          {words.rule && <p className="text-xs [overflow-wrap:anywhere] text-muted-foreground"><Ltr><code>{permission.text}</code></Ltr></p>}
          {permission.asked && <p className="text-xs [overflow-wrap:anywhere] text-muted-foreground">{t('asked')} <Ltr>{permission.asked}</Ltr></p>}
          <p className="text-xs text-muted-foreground">
            {owner !== undefined && <><bdi className="text-foreground">{owner}</bdi>{' · '}</>}
            {permission.since ? t('since', { time: moment(permission.since) }) : t('ageUnknown')}
          </p>
          {permission.folder && <p className="text-xs [overflow-wrap:anywhere] text-muted-foreground">{t('onlyIn', { folder: `\u2066${permission.folder}\u2069` })}</p>}
          {permission.thread_id && permission.project_id && <Link className="text-xs font-medium text-accent-line hover:underline"
            to="/projects/$projectId/threads/$threadId" params={{ projectId: permission.project_id, threadId: permission.thread_id }}>{t('conversation')}</Link>}
        </div>
        {permission.withdraw === 'here' && <Button type="button" size="sm" variant="outline" disabled={withdraw.isPending}
          aria-label={t('withdrawOne', { what: words.plain })} onClick={() => {
            attempt.current = attemptFor(attempt.current, { id: permission.id })
            withdraw.mutate(attempt.current.commandId)
          }}>{withdraw.isPending ? t('withdrawing') : t('withdraw')}</Button>}
      </div>
      {permission.withdraw === 'ending' && <p className="text-xs text-warning">{t('ending')}</p>}
      {permission.withdraw === 'with_repository_settings' && <p className="text-xs text-muted-foreground">{t('shared')}</p>}
      {withdraw.error && <ErrorLine error={withdraw.error} />}
    </li>
  )
}

/** What it lets an agent do, in the page's words where it has some; `rule` when the rule stands under them. */
function useWords({ allows, text }: StandingPermission): { text: ReactNode; plain: string; rule: boolean } {
  const t = useMessages(lastingMessages)
  const option = useOptionWords()
  // A command, a path or a host reads left to right inside either language.
  const isolated = (what: string) => `\u2066${what}\u2069`
  const said = (plain: string, rule = false) => ({ text: plain, plain, rule })
  if (allows === 'answer') return said(option(text, 'allow_always')?.text ?? `\u2068${text}\u2069`)
  if (allows === 'folder') return said(t('outside', { what: isolated(text) }))
  for (const { rule, say } of RULES) {
    const found = rule.exec(text)
    if (found !== null) return said(t(say, { what: isolated((found.groups?.what ?? '').replace('__', ' · ')) }), true)
  }
  return { text: <Ltr><code>{text}</code></Ltr>, plain: text, rule: false }
}
