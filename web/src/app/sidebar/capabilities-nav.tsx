// One job: what the agents can use, by where it comes from, and the projects that choose among it.
import { Link, useLocation } from '@tanstack/react-router'
import { Blocks, FolderGit2, Library, ToyBrick } from 'lucide-react'
import type { ReactNode } from 'react'
import { useWorkProjects } from '@/app/home'
import { useMessages } from '@/i18n'
import { sidebarMessages } from './messages'
import { listRow } from './row-style'

const LIBRARY = [['plugin', 'kindPlugins'], ['skill', 'kindSkills'], ['mcp', 'kindMcp']] as const
const NATIVE = [['marketplace', 'marketplace'], ['installed', 'installed'], ['skills', 'kindSkills'], ['mcp', 'mcpServers']] as const
const icon = 'size-4 text-muted-foreground'

export function CapabilitiesNav({ filter }: { filter: string }) {
  const t = useMessages(sidebarMessages)
  const { pathname, search } = useLocation()
  const { tab, kind } = search as { tab?: string; kind?: string }
  const inLibrary = pathname.endsWith('/library')
  const inAddOns = pathname.endsWith('/add-ons')
  const { projects } = useWorkProjects()
  const q = filter.trim().toLowerCase()
  const listed = projects?.filter(project => project.name.toLowerCase().includes(q)) ?? []
  return (
    <section aria-label={t('extensions')} className="space-y-3">
      <Group label={t('readyToUse')}>
        <Link to="/extensions/add-ons" aria-current={inAddOns ? 'page' : undefined} className={listRow(inAddOns)}>
          <ToyBrick aria-hidden className={icon} />{t('addOns')}</Link>
      </Group>
      <Group label={t('nativeClis')}>
        {NATIVE.map(([id, label]) => {
          const here = !inLibrary && !inAddOns && (tab ?? 'marketplace') === id
          return <Link key={id} to="/extensions" search={previous => ({ settings: previous.settings, agent: previous.agent, cli: previous.cli, project: previous.project, tab: id })}
            aria-current={here ? 'page' : undefined} className={listRow(here)}><Blocks aria-hidden className={icon} />{t(label)}</Link>
        })}
      </Group>
      <Group label={t('shadowsLibrary')}>
        {LIBRARY.map(([id, label]) => {
          const here = inLibrary && (kind ?? 'plugin') === id
          return <Link key={id} to="/extensions/library" search={{ kind: id }}
            aria-current={here ? 'page' : undefined} className={listRow(here)}><Library aria-hidden className={icon} />{t(label)}</Link>
        })}
      </Group>
      {listed.length > 0 && <Group label={t('projectAccess')}>
        {listed.map(project => <Link key={project.id} to="/projects/$projectId/settings" params={{ projectId: project.id }}
          search={{ section: 'agents', panel: 'access' }} className={listRow(false)}>
          <FolderGit2 aria-hidden className={icon} /><bdi className="truncate">{project.name}</bdi>
        </Link>)}
      </Group>}
    </section>
  )
}

function Group({ label, children }: { label: string; children: ReactNode }) {
  return <div className="space-y-0.5"><h2 className="px-2.5 pt-1.5 pb-0.5 text-xs text-muted-foreground">{label}</h2>{children}</div>
}
