import { useEffect } from 'react'
import { useNavigate, type RegisteredRouter, type InferFullSearchSchema } from '@tanstack/react-router'
type SectionId = NonNullable<InferFullSearchSchema<RegisteredRouter['routeTree']>['settings']>

export type ExtensionReturn = {
  projectId: string
  role: 'planner' | 'ui_ux'
  cli: 'codex' | 'claude-code'
  panel: 'access'
}

export function readExtensionReturn(input: Record<string, unknown>): ExtensionReturn | undefined {
  const { projectId, role, cli, panel } = input
  if (typeof projectId !== 'string' || !/^[a-zA-Z0-9_-]{1,128}$/.test(projectId) ||
      (role !== 'planner' && role !== 'ui_ux') || (cli !== 'codex' && cli !== 'claude-code') ||
      panel !== 'access') return undefined
  return { projectId, role, cli, panel }
}

export function useOpenSettings(): (section: SectionId, agent?: string) => void {
  const navigate = useNavigate()
  return (section, agent) => {
    void navigate({ to: '.', search: previous => ({ ...previous, settings: section, agent: section === 'agents' ? agent : undefined }) })
  }
}

/** Ctrl+, (Cmd+, on a Mac) opens General over any page, the sidebar shown or not. */
export function useSettingsShortcut(): void {
  const navigate = useNavigate()
  useEffect(() => {
    const keydown = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey || event.code !== 'Comma') return
      event.preventDefault()
      void navigate({ to: '.', search: previous => ({ ...previous, settings: previous.settings ?? 'general' }) })
    }
    window.addEventListener('keydown', keydown)
    return () => window.removeEventListener('keydown', keydown)
  }, [navigate])
}

/** Opens the Shadows library: what a person imported for AYLUL's and the projects' agents. */
export function useOpenLibrary(): () => void {
  const navigate = useNavigate()
  return () => { void navigate({ to: '/extensions/library' }) }
}

export function useCloseSettings(): () => void {
  const navigate = useNavigate()
  return () => {
    void navigate({ to: '.', search: previous => ({ ...previous, settings: undefined, agent: undefined }) })
  }
}

export type ProjectSettingsSearch = {
  section?: 'agents' | 'work' | 'permissions' | 'environment' | 'structure' | 'general' | 'modes' | 'code'
  agent_role?: 'planner' | 'ui_ux'
  cli?: 'codex' | 'claude-code'
  panel?: 'instructions' | 'access'
}

function oneOf<T extends string>(value: unknown, allowed: readonly T[]): T | undefined {
  return allowed.find(entry => entry === value)
}

/** Unknown values fall away, so the page applies its own defaults. */
export function parseProjectSettingsSearch(search: Record<string, unknown>): ProjectSettingsSearch {
  return {
    section: oneOf(search.section, ['agents', 'work', 'permissions', 'environment', 'structure', 'general', 'modes', 'code'] as const),
    agent_role: oneOf(search.agent_role, ['planner', 'ui_ux'] as const),
    cli: oneOf(search.cli, ['codex', 'claude-code'] as const),
    panel: oneOf(search.panel, ['instructions', 'access'] as const),
  }
}

/** Changes project-settings choices on the current route and keeps every other search value. */
export function useChangeProjectSettings(): (change: Partial<ProjectSettingsSearch>) => void {
  const navigate = useNavigate()
  return change => {
    void navigate({ to: '.', search: previous => ({ ...previous, ...change }) })
  }
}
