import { useMessages } from '@/i18n'
import { sidebarMessages } from './messages'
// One job: the AYLUL workspace's agents as a tree — each folds open to its
// conversations and settings, and opens a new conversation from its row.

import { cn } from 'cn'
import { useQuery } from '@tanstack/react-query'
import { Link, useSearch, useParams } from '@tanstack/react-router'
import { Bot, ChevronRight, Plus, Settings } from 'lucide-react'
import { useState } from 'react'
import { type Agent, agentsQuery, providersQuery } from '@/api/aylul-profiles'
import { threadQuery } from '@/api/threads'
import { useProjectEvents } from '@/stream'
import { dayAt, type Marked, StandingMark, useStanding } from '../home'
import { ReadLine } from '../read-line'
import { listRow } from './row-style'
import { ThreadList } from './thread-list'
import { colorOf } from '@/app/agents'
import { useOpenSettings } from '@/app/navigation'
import { SkeletonContent } from '@/components/ui/skeleton'

export function AgentList({ filter = '' }: { filter?: string }) {
  const t = useMessages(sidebarMessages)
  const agents = useQuery(agentsQuery)
  const providers = useQuery(providersQuery)
  // The AYLUL project's stream keeps the conversation lists fresh.
  useProjectEvents(agents.data?.project_id)
  const { day } = useStanding(agents.data?.project_id)
  const { threadId } = useParams({ strict: false })
  // The open conversation's agent starts unfolded, so the page shows where it is.
  const thread = useQuery({ ...threadQuery(threadId ?? ''), enabled: threadId !== undefined })
  const currentAgent = thread.data?.profile ?? undefined
  const [toggled, setToggled] = useState<Record<string, boolean>>({})
  const allAgents = agents.data?.agents
  const q = filter.trim().toLowerCase()
  const list = allAgents === undefined || q === ''
    ? allAgents
    : allAgents.filter((a) => a.name.toLowerCase().includes(q) || (a.description?.toLowerCase().includes(q) ?? false))

  return (
    <div className="flex flex-col gap-2">
      <ReadLine read={[agents, providers]} narrow />
      {agents.isPending && !agents.error && <SkeletonContent label={t('loadAgents')} className="px-2.5" />}
      {providers.data?.length === 0 ? (
        <EmptyHint to="providers" action={t('addProvider')}
          detail={t('providerHelp')} />
      ) : allAgents?.length === 0 ? (
        <EmptyHint to="agents" action={t('addAgent')}
          detail={t('agentHelp')} />
      ) : list?.length === 0 ? (
        <p className="px-2.5 py-1.5 text-xs text-muted-foreground">{t('noAgents')}</p>
      ) : null}
      {list !== undefined && list.length > 0 && agents.data !== undefined && (
        <ul className="space-y-1">
          {list.map((agent) => {
            const open = toggled[agent.slug] ?? (agent.slug === currentAgent || q !== '')
            return (
              <AgentRow
                key={agent.slug}
                agent={agent}
                projectId={agents.data.project_id}
                // What it does as a member of a group is told on the group's row.
                stands={day && dayAt(day, (at, slug) => slug === agent.slug && at.group_id === null)}
                open={open}
                current={agent.slug === currentAgent}
                selected={threadId}
                onToggle={() => setToggled((t) => ({ ...t, [agent.slug]: !open }))}
              />
            )
          })}
        </ul>
      )}
    </div>
  )
}

function EmptyHint({ to, action, detail }: {
  to: 'providers' | 'agents'
  action: string
  detail: string
}) {
  const openSettings = useOpenSettings()
  return (
    <div className="space-y-1.5 rounded-lg border border-border px-3 py-2.5">
      <button
        type="button"
        className="text-sm font-medium text-foreground underline underline-offset-4 hover:no-underline"
        onClick={() => openSettings(to, to === 'agents' ? 'new' : undefined)}
      >
        {action}
      </button>
      <p className="text-xs leading-relaxed text-muted-foreground">{detail}</p>
    </div>
  )
}

/** Laid out like a project row: the row folds, the plus opens a draft. */
function AgentRow({ agent, projectId, stands, open, current, selected, onToggle }: {
  agent: Agent
  /** The hidden assistant project every AYLUL conversation lives in. */
  projectId: string
  stands: Marked | undefined
  open: boolean
  current: boolean
  selected?: string
  onToggle: () => void
}) {
  const t = useMessages(sidebarMessages)
  const sectionId = `agent-${agent.slug}-section`
  return (
    <li>
      <div className="group relative flex items-start">
        <button
          type="button"
          onClick={onToggle}
          aria-expanded={open}
          aria-controls={sectionId}
          className={cn(
            'flex min-w-0 flex-1 items-center gap-2 rounded-lg py-1.5 ps-2.5 pe-8 text-start text-sm text-sidebar-foreground outline-none hover:bg-foreground/6 focus-visible:ring-2 focus-visible:ring-ring/60',
            current && 'font-medium',
          )}
        >
          <Bot
            aria-hidden
            className="size-4 shrink-0"
            data-color={colorOf(agent.character_color).id}
            style={{ color: colorOf(agent.character_color).swatch }}
          />
          <span className="min-w-0 flex-1 text-start">
            <span dir="auto" className="block w-fit max-w-full truncate">{agent.name}</span>
            {agent.description && (
              <span dir="auto" className="block w-fit max-w-full truncate text-xs font-normal text-muted-foreground">
                {agent.description}
              </span>
            )}
          </span>
          {stands && <StandingMark of={stands} />}
          <ChevronRight
            aria-hidden
            className={cn('size-3.5 shrink-0 text-muted-foreground transition-transform duration-150 group-hover:opacity-0 motion-reduce:transition-none', open ? 'rotate-90' : 'rtl:-scale-x-100')}
          />
        </button>
        <Link
          to="/aylul/agents/$slug/new"
          params={{ slug: agent.slug }}
          aria-label={t('withAgent', { name: agent.name })}
          title={t('newConversation')}
          className="absolute top-1 end-1 rounded-md p-1 text-muted-foreground opacity-0 transition-opacity outline-none group-hover:opacity-100 hover:bg-foreground/8 hover:text-sidebar-foreground focus-visible:opacity-100 focus-visible:ring-2 focus-visible:ring-ring/60 pointer-coarse:opacity-100"
        >
          <Plus aria-hidden className="size-4" />
        </Link>
      </div>
      <div id={sectionId} className="ps-6">
        {open && (
          <>
            <ThreadList projectId={projectId} profile={agent.slug} selected={selected} />
            <AgentSettingsLink slug={agent.slug} />
          </>
        )}
      </div>
    </li>
  )
}

function AgentSettingsLink({ slug }: { slug: string }) {
  const t = useMessages(sidebarMessages)
  const search = useSearch({ from: '__root__' })
  const isSelected = search.settings === 'agents' && search.agent === slug
  const openSettings = useOpenSettings()
  return (
    <button
      type="button"
      onClick={() => openSettings('agents', slug)}
      aria-current={isSelected ? 'page' : undefined}
      className={cn(listRow(isSelected), !isSelected && 'text-muted-foreground')}
    >
      <Settings className="size-4" aria-hidden />
      {t('agentSettings')}
    </button>
  )
}
