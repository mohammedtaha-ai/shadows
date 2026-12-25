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
import { AgentsSection } from './sections/agents'
import { ExternalAgentsSection } from './sections/external-agents'
import { LastingPermissions } from '@/app/permissions'
import { UsageSection } from './sections/usage'
import { CodeSection } from './sections/code'
import { VoiceSection } from './sections/voice'
import { NotificationsSection } from '@/app/news/notifications-section'
import { useCloseSettings, useOpenSettings } from '@/app/navigation'
import { useMessages } from '@/i18n'
import { settingsMessages } from './messages'
import { useSectionLabels } from './section-labels'

// A section with a half-filled form reports it, so nothing but its own Save or Cancel leaves it.
const CONTENT: Partial<Record<SectionId, ComponentType<{ onUnsavedChange?: (unsaved: boolean) => void }>>> = {
  general: GeneralSection, account: AccountSection, providers: ProvidersSection, clis: ClisSection, agents: AgentsSection,
  'external-agents': ExternalAgentsSection, permissions: () => <LastingPermissions />, usage: UsageSection, code: CodeSection, advanced: AdvancedSection,
  window: DesktopPreferencesControls, voice: VoiceSection, notifications: NotificationsSection,
  ...Object.fromEntries(desktopSettingsSections.map(section => [section.id, section.content])),
}

export function SettingsDialog() {
  const { settings } = useSearch({ from: '__root__' })
  const close = useCloseSettings()
  const open = useOpenSettings()
  const t = useMessages(settingsMessages)
  const labels = useSectionLabels()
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
        {/* Two columns leave a phone's section too narrow to read, so there the
            names wrap above it, clear of the close button. */}
        <nav
          aria-label={t('dialogLabel')}
          className="flex shrink-0 gap-1 overflow-y-auto border-b border-border bg-sidebar px-3 py-3 max-md:max-h-[40%] max-md:flex-wrap max-md:pe-12 md:w-56 md:flex-col md:gap-4 md:border-e md:border-b-0 md:py-4"
        >
          {GROUPS.map(group => {
            const items = sections.filter(section => section.group === group)
            return items.length > 0 && (
              <div key={group} className="flex gap-1 max-md:contents md:flex-col md:gap-px">
                <h2 className="px-2.5 pb-1 text-xs font-medium text-faint-foreground max-md:sr-only">{labels.group(group)}</h2>
                {items.map(section => (
                  <button
                    key={section.id}
                    type="button"
                    disabled={unsaved && selected?.id !== section.id}
                    aria-current={selected?.id === section.id ? 'page' : undefined}
                    className={cn(
                      'rounded-lg px-2.5 py-1.5 text-start text-[0.8125rem] outline-none transition-colors focus-visible:ring-3 focus-visible:ring-ring/50 disabled:opacity-50',
                      selected?.id === section.id
                        ? 'bg-sidebar-selected font-medium text-accent-foreground'
                        : 'text-muted-foreground hover:bg-sidebar-accent hover:text-foreground',
                    )}
                    onClick={() => open(section.id)}
                  >
                    {labels.section(section)}
                  </button>
                ))}
                {group === 'Agents & models' && !unsaved && (
                  <Link to="/extensions" className="flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-[0.8125rem] whitespace-nowrap text-muted-foreground outline-none hover:bg-sidebar-accent hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50">
                    {t('capabilities')}<ArrowUpRight aria-label={t('ownPage')} className="size-3.5 rtl:-scale-x-100" />
                  </Link>
                )}
              </div>
            )
          })}
        </nav>
        <div className="min-h-0 min-w-0 flex-1 overflow-y-auto px-5 py-5 max-sm:px-4 max-sm:py-4 sm:px-8 sm:py-6">
          <DialogTitle className="mb-5 pe-8 text-lg font-semibold tracking-tight text-foreground">{selected ? labels.section(selected) : t('sectionGeneral')}</DialogTitle>
          {Content && <Content key={selected?.id} onUnsavedChange={setUnsaved} />}
        </div>
      </DialogContent>
    </Dialog>
  )
}
