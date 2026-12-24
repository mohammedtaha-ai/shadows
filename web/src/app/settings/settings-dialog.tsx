// One job: the app's settings, one section at a time, in groups.
import { cn } from 'cn'
import { type ComponentType, useState } from 'react'
import { Link, useSearch } from '@tanstack/react-router'
import { ArrowUpRight } from 'lucide-react'
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog'
import { GROUPS, type SectionId, visibleSections } from './sections'
import { AdvancedSection } from './sections/advanced'
import { ClisSection } from './sections/clis'
import { GeneralSection } from './sections/general'
import { AccountSection } from './sections/account'
import { DesktopPreferencesControls } from './desktop-preferences'
import { desktopSettingsSections } from '@/app/desktop'
import { ProvidersSection } from './sections/providers'
import { RoleModelsSection } from './sections/role-models'
import { AgentsSection } from './sections/agents'
import { ExternalAgentsSection } from './sections/external-agents'
import { UsageSection } from './sections/usage'
import { CodeSection } from './sections/code'
import { VoiceSection } from './sections/voice'
import { useCloseSettings, useOpenSettings } from '@/app/navigation'

// A section with a half-filled form reports it, so nothing but its own Save or Cancel leaves it.
const CONTENT: Partial<Record<SectionId, ComponentType<{ onUnsavedChange?: (unsaved: boolean) => void }>>> = {
  general: GeneralSection, account: AccountSection, providers: ProvidersSection, 'role-models': RoleModelsSection, clis: ClisSection, agents: AgentsSection,
  'external-agents': ExternalAgentsSection, usage: UsageSection, code: CodeSection, advanced: AdvancedSection,
  window: DesktopPreferencesControls, voice: VoiceSection,
  ...Object.fromEntries(desktopSettingsSections.map(section => [section.id, section.content])),
}

export function SettingsDialog() {
  const { settings } = useSearch({ from: '__root__' })
  const close = useCloseSettings()
  const open = useOpenSettings()
  const sections = visibleSections()
  const selected = sections.find(section => section.id === settings)
  const Content = selected ? CONTENT[selected.id] : undefined
  const [unsaved, setUnsaved] = useState(false)

  return (
    <Dialog
      open={selected !== undefined}
      onOpenChange={value => { if (!value && !unsaved) close() }}
    >
      <DialogContent
        className="flex h-[min(680px,calc(100dvh-2rem))] flex-col gap-0 overflow-hidden p-0 sm:max-w-[980px] md:flex-row"
        finalFocus={() => document.querySelector<HTMLButtonElement>('[data-settings-trigger]')}
      >
        <nav
          aria-label="Settings sections"
          className="flex shrink-0 gap-1 overflow-auto border-b border-border bg-sidebar px-3 py-2.5 max-md:me-12 max-md:rounded-ee-xl max-md:border-e md:w-56 md:flex-col md:gap-4 md:border-e md:border-b-0 md:py-4"
        >
          {GROUPS.map(group => {
            const items = sections.filter(section => section.group === group)
            return items.length > 0 && (
              <div key={group} className="flex shrink-0 gap-1 md:flex-col md:gap-px">
                <h2 className="px-2.5 pb-1 text-xs font-medium text-faint-foreground max-md:hidden">{group}</h2>
                {items.map(section => (
                  <button
                    key={section.id}
                    type="button"
                    disabled={unsaved && selected?.id !== section.id}
                    aria-current={selected?.id === section.id ? 'page' : undefined}
                    className={cn(
                      'rounded-lg px-2.5 py-1.5 text-start text-[13px] whitespace-nowrap outline-none transition-colors focus-visible:ring-3 focus-visible:ring-ring/50 disabled:opacity-50',
                      selected?.id === section.id
                        ? 'bg-sidebar-selected font-medium text-accent-foreground'
                        : 'text-muted-foreground hover:bg-sidebar-accent hover:text-foreground',
                    )}
                    onClick={() => open(section.id)}
                  >
                    {section.label}
                  </button>
                ))}
                {group === 'Agents & models' && !unsaved && (
                  <Link to="/extensions" className="flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-[13px] whitespace-nowrap text-muted-foreground outline-none hover:bg-sidebar-accent hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50">
                    Capabilities<ArrowUpRight aria-label="Opens its own page" className="size-3.5" />
                  </Link>
                )}
              </div>
            )
          })}
        </nav>
        <div className="min-h-0 min-w-0 flex-1 overflow-y-auto px-5 py-5 sm:px-8 sm:py-6">
          <DialogTitle className="mb-5 pe-8 text-lg font-semibold tracking-tight text-foreground">{selected?.label}</DialogTitle>
          {Content && <Content key={selected?.id} onUnsavedChange={setUnsaved} />}
        </div>
      </DialogContent>
    </Dialog>
  )
}
