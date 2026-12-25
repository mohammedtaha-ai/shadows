import { SkeletonContent } from '@/components/ui/skeleton'
// One job: the main pane of the AYLUL workspace when no conversation is open —
// the next step, a provider and then an agent, until both exist.

import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { Bot, MessageSquare, Server } from 'lucide-react'
import { agentsQuery, providersQuery } from '@/api/aylul-profiles'
import { buttonVariants } from '@/components/ui/button'
import { Panel } from '@/components/ui/panel'
import { ErrorLine } from '../error-line'
import { useOpenSettings } from '@/app/navigation'
import { outfitOf } from './outfits'

export function AylulHome() {
  const providers = useQuery(providersQuery)
  const agents = useQuery(agentsQuery)
  const error = providers.error ?? agents.error

  if (error !== null) {
    return <div className="flex flex-1 items-center justify-center p-8"><ErrorLine error={error} /></div>
  }
  if (providers.data?.length === 0) {
    return <Step icon={Server} title="Add a provider first" to="providers" action="Add a provider"
      detail="A provider is an Anthropic-compatible URL, its key and its models. Enter it once; every agent on it shares the key." />
  }
  if (agents.data?.agents.length === 0) {
    return <Step icon={Bot} title="Add an agent to start" to="agents" action="New agent"
      detail="An agent runs on one provider and keeps its own conversations, model and variables." />
  }
  if (providers.data === undefined || agents.data === undefined) {
    return (
      <SkeletonContent label="Looking for your agents…" layout="cards" className="flex-1 overflow-y-auto px-8 py-8" />
    )
  }
  const providerList = providers.data

  return (
    <div className="flex flex-1 flex-col overflow-y-auto px-4 py-8 sm:px-8">
      <div className="mx-auto flex w-full max-w-5xl flex-col gap-6">
        <header className="space-y-1">
          <h1 className="text-xl font-semibold tracking-tight">AYLUL</h1>
          <p className="text-sm text-muted-foreground">Your own assistants. Ask what is going on, or think an idea through before it becomes a plan.</p>
        </header>
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
          {agents.data.agents.map(agent => {
            const provider = providerList.find(p => p.slug === agent.provider)
            return (
              <Link key={agent.slug} to="/aylul/agents/$slug/new" params={{ slug: agent.slug }} className="group block">
                <Panel className="flex h-full flex-col justify-between gap-4 p-5 transition-all group-hover:border-accent-line/45">
                  <div className="flex items-center gap-4">
                    <img src={outfitOf(agent.outfit).image} alt="" className="size-16 shrink-0 rounded-xl object-contain" />
                    <div className="min-w-0 flex-1 space-y-0.5">
                      <h2 dir="auto" className="truncate text-sm font-semibold text-foreground">{agent.name}</h2>
                      <p dir="auto" className="line-clamp-2 text-xs text-muted-foreground">
                        {agent.description || (agent.engine === 'shadows' ? 'Knows your projects' : 'Works in its own folder')}
                      </p>
                    </div>
                    <span className="inline-flex shrink-0 items-center gap-1.5 rounded-lg border border-accent-line/30 bg-accent-line/15 px-2.5 py-1 text-xs font-medium text-foreground transition-colors group-hover:bg-accent-line/30">
                      <MessageSquare aria-hidden className="size-3.5" />Talk
                    </span>
                  </div>
                  <p className="flex flex-wrap items-center gap-x-2 border-t border-border pt-3 text-2xs text-muted-foreground">
                    <span>{agent.engine === 'shadows' ? 'Shadows engine' : 'Claude Code'}</span>·
                    <span>{provider?.name ?? agent.provider}</span>·
                    <span className="font-mono">{agent.default_model}</span>
                  </p>
                </Panel>
              </Link>
            )
          })}
        </div>
      </div>
    </div>
  )
}

function Step({ icon: Icon, title, detail, to, action }: {
  icon: typeof Bot
  title: string
  detail: string
  to: 'providers' | 'agents'
  action: string
}) {
  const openSettings = useOpenSettings()
  return (
    <div className="flex flex-1 flex-col items-center justify-center gap-4 p-8 text-center">
      <Panel size="lg" className="flex max-w-md flex-col items-center gap-4">
        <div className="flex size-14 items-center justify-center rounded-2xl border border-accent-line/40 bg-accent-line/15">
          <Icon aria-hidden className="size-7 text-accent-line" />
        </div>
        <div className="space-y-1.5">
          <h1 className="text-base font-semibold text-foreground">{title}</h1>
          <p className="max-w-sm text-sm text-muted-foreground">{detail}</p>
        </div>
        <button
          type="button"
          className={buttonVariants({ className: 'pill-active' })}
          onClick={() => openSettings(to, to === 'agents' ? 'new' : undefined)}
        >
          {action}
        </button>
      </Panel>
    </div>
  )
}
