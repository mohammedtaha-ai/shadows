// One job: what the agents can use, by where it comes from, and the projects that choose among it.
import { tr } from '@/i18n'
import { Link, useLocation } from '@tanstack/react-router'
import { Blocks, FolderGit2, Library, Network, ToyBrick } from 'lucide-react'
import { useWorkProjects } from '@/app/home/feed'
import { NavHeading } from './nav-item'
import { navIcon, navLink, navRow } from './nav-row'

const LIBRARY = [['plugin', tr('shell.plugins')], ['skill', tr('shell.skills')], ['mcp', tr('shell.mcpTools')]] as const
const NATIVE = [['marketplace', tr('shell.marketplace')], ['installed', tr('shell.installed')], ['skills', tr('shell.skills')], ['mcp', tr('shell.mcpServers')]] as const

export function CapabilitiesNav({ filter }: { filter: string }) {
  const { pathname, search } = useLocation()
  const { tab, kind } = search as { tab?: string; kind?: string }
  const inLibrary = pathname.endsWith('/library')
  const inAddOns = pathname.endsWith('/add-ons')
  const inStructures = pathname.startsWith('/extensions/structures')
  const { projects } = useWorkProjects()
  const q = filter.trim().toLowerCase()
  const listed = projects?.filter(project => project.name.toLowerCase().includes(q)) ?? []
  return (
    <div className="space-y-4">
      <div>
        <NavHeading>{tr('shell.readyToUse')}</NavHeading>
        <Link to="/extensions/add-ons" aria-current={inAddOns ? 'page' : undefined} className={navRow(inAddOns)}>
          <ToyBrick aria-hidden className={navIcon} />{tr('shell.addOns')}</Link>
      </div>
      <div>
        <NavHeading>{tr('shell.howProjectsAreBuilt')}</NavHeading>
        <Link to="/extensions/structures" aria-current={inStructures ? 'page' : undefined} className={navRow(inStructures)}>
          <Network aria-hidden className={navIcon} />{tr('shell.structures')}</Link>
      </div>
      <div>
        <NavHeading>{tr('shell.claudeCodeAndCodex')}</NavHeading>
        {NATIVE.map(([id, label]) => {
          const here = !inLibrary && !inAddOns && !inStructures && (tab ?? 'marketplace') === id
          return <Link key={id} to="/extensions" search={previous => ({ settings: previous.settings, agent: previous.agent, cli: previous.cli, project: previous.project, tab: id })}
            aria-current={here ? 'page' : undefined} className={navRow(here)}><Blocks aria-hidden className={navIcon} />{label}</Link>
        })}
      </div>
      <div>
        <NavHeading>{tr('shell.shadowsLibrary')}</NavHeading>
        {LIBRARY.map(([id, label]) => {
          const here = inLibrary && (kind ?? 'plugin') === id
          return <Link key={id} to="/extensions/library" search={{ kind: id }}
            aria-current={here ? 'page' : undefined} className={navRow(here)}><Library aria-hidden className={navIcon} />{label}</Link>
        })}
      </div>
      {listed.length > 0 && <div>
        <NavHeading>{tr('shell.whatEachProjectsAgentsMayUse')}</NavHeading>
        {listed.map(project => <Link key={project.id} to="/projects/$projectId/settings" params={{ projectId: project.id }}
          search={{ section: 'agents', panel: 'access' }} className={navLink}>
          <FolderGit2 aria-hidden className={navIcon} /><bdi className="truncate">{project.name}</bdi>
        </Link>)}
      </div>}
    </div>
  )
}
