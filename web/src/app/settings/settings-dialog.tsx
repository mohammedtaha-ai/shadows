// One job: the app's settings, one section at a time, in groups.
import { tr } from '@/i18n'
import { cn } from 'cn'
import { type ComponentType, lazy, Suspense, useState } from 'react'
import { Link, useSearch } from '@tanstack/react-router'
import { ArrowUpRight } from 'lucide-react'
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog'
import { GROUP_NAMES, GROUPS, type SectionId, visibleSections } from './sections'
import { desktopSettingsSections } from '@/app/desktop'
import { useCloseSettings, useOpenSettings } from '@/app/navigation'

// Each section is fetched when it is first opened.
const AdvancedSection = lazy(() => import('./sections/advanced').then(m => ({ default: m.AdvancedSection })))
const ClisSection = lazy(() => import('./sections/clis').then(m => ({ default: m.ClisSection })))
const GeneralSection = lazy(() => import('./sections/general').then(m => ({ default: m.GeneralSection })))
const AccountSection = lazy(() => import('./sections/account').then(m => ({ default: m.AccountSection })))
const DesktopPreferencesControls = lazy(() => import('./desktop-preferences').then(m => ({ default: m.DesktopPreferencesControls })))
const ProvidersSection = lazy(() => import('./sections/providers').then(m => ({ default: m.ProvidersSection })))
const RoleModelsSection = lazy(() => import('./sections/role-models').then(m => ({ default: m.RoleModelsSection })))
const AgentsSection = lazy(() => import('./sections/agents').then(m => ({ default: m.AgentsSection })))
const ExternalAgentsSection = lazy(() => import('./sections/external-agents').then(m => ({ default: m.ExternalAgentsSection })))
const UsageSection = lazy(() => import('./sections/usage').then(m => ({ default: m.UsageSection })))
const CodeSection = lazy(() => import('./sections/code').then(m => ({ default: m.CodeSection })))
const VoiceSection = lazy(() => import('./sections/voice').then(m => ({ default: m.VoiceSection })))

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
          aria-label={tr('settings.settingsSections')}
          className="flex shrink-0 gap-1 overflow-auto border-b border-border bg-sidebar px-3 py-2.5 max-md:me-12 max-md:rounded-ee-xl max-md:border-e md:w-56 md:flex-col md:gap-4 md:border-e md:border-b-0 md:py-4"
        >
          {GROUPS.map(group => {
            const items = sections.filter(section => section.group === group)
            return items.length > 0 && (
              <div key={group} className="flex shrink-0 gap-1 md:flex-col md:gap-px">
                <h2 className="px-2.5 pb-1 text-xs font-medium text-faint-foreground max-md:hidden">{GROUP_NAMES[group]}</h2>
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
                    {tr('settings.capabilities')}<ArrowUpRight aria-label={tr('settings.opensItsOwnPage')} className="size-3.5" />
                  </Link>
                )}
              </div>
            )
          })}
        </nav>
        <div className="min-h-0 min-w-0 flex-1 overflow-y-auto px-5 py-5 sm:px-8 sm:py-6">
          <DialogTitle className="mb-5 pe-8 text-lg font-semibold tracking-tight text-foreground">{selected?.label}</DialogTitle>
          <Suspense fallback={null}>{Content && <Content key={selected?.id} onUnsavedChange={setUnsaved} />}</Suspense>
        </div>
      </DialogContent>
    </Dialog>
  )
}
