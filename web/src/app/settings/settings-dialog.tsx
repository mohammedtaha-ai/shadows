import { cn } from 'cn'
import { type ComponentType, useState } from 'react'
import { useSearch } from '@tanstack/react-router'
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog'
import { type SectionId, visibleSections } from './sections'
import { GeneralSection } from './sections/general'
import { AccountSection } from './sections/account'
import { desktopSettingsSections } from '@/app/desktop'
import { ProvidersSection } from './sections/providers'
import { AgentsSection } from './sections/agents'
import { ExternalAgentsSection } from './sections/external-agents'
import { UsageSection } from './sections/usage'
import { PluginsSection } from './sections/plugins'
import { CodeSection } from './sections/code'
import { useCloseSettings, useOpenSettings } from '@/app/navigation'
import { useMessages } from '@/i18n'
import { settingsMessages } from './messages'
import { codeMessages } from './code-messages'

const SECTION_KEYS = {
  account: 'sectionAccount', general: 'sectionGeneral', providers: 'sectionProviders', agents: 'sectionAgents',
  'external-agents': 'sectionExternalAgents', plugins: 'sectionPlugins', code: 'sectionCode', usage: 'sectionUsage',
} as const
const DESKTOP_KEYS = { character: 'sectionCharacter', core: 'sectionCore' } as const
const GROUP_KEYS = { You: 'groupYou', AI: 'groupAi', 'This machine': 'groupMachine' } as const

// A section with a half-filled form reports it, so nothing but its own Save or Cancel leaves it.
const CONTENT: Partial<Record<SectionId, ComponentType<{ onUnsavedChange?: (unsaved: boolean) => void }>>> = {
  general: GeneralSection, account: AccountSection, providers: ProvidersSection, agents: AgentsSection, 'external-agents': ExternalAgentsSection, usage: UsageSection, plugins: PluginsSection, code: CodeSection,
  ...Object.fromEntries(desktopSettingsSections.map(section => [section.id, section.content])),
}

export function SettingsDialog() {
  const { settings } = useSearch({ from: '__root__' })
  const close = useCloseSettings()
  const open = useOpenSettings()
  const t = useMessages(settingsMessages)
  const c = useMessages(codeMessages)
  const labelOf = (section: { id: string; label: string }) => section.id in SECTION_KEYS ? t(SECTION_KEYS[section.id as keyof typeof SECTION_KEYS])
    : section.id in DESKTOP_KEYS ? c(DESKTOP_KEYS[section.id as keyof typeof DESKTOP_KEYS]) : section.label
  const sections = visibleSections()
  const selected = sections.find(section => section.id === settings)
  const Content = selected ? CONTENT[selected.id] : undefined
  const [unsaved, setUnsaved] = useState(false)

  return (
    <Dialog
      open={settings !== undefined}
      onOpenChange={value => { if (!value && !unsaved) close() }}
    >
      <DialogContent
        className="h-[min(620px,calc(100dvh-2rem))] grid-cols-[minmax(140px,220px)_minmax(0,1fr)] gap-0 overflow-hidden border-accent-line/25 bg-popover/95 p-0 backdrop-blur-2xl max-sm:grid-cols-1 max-sm:grid-rows-[auto_minmax(0,1fr)] sm:max-w-[920px]"
        finalFocus={() => document.querySelector<HTMLButtonElement>('[data-settings-trigger]')}
      >
        {/* Two columns leave a phone's section too narrow to read, so there the
            names wrap above it, clear of the close button. */}
        <nav
          aria-label={t('dialogLabel')}
          className="overflow-y-auto border-e border-border bg-sidebar/80 px-3 py-5 max-sm:flex max-sm:flex-wrap max-sm:gap-1 max-sm:border-e-0 max-sm:border-b max-sm:py-3 max-sm:pe-12"
        >
          {(['You', 'AI', 'This machine'] as const).map(group => {
            const items = sections.filter(section => section.group === group)
            return items.length > 0 && (
              <div key={group} className="mb-5 space-y-1 max-sm:contents">
                <h2 className="px-2.5 pb-1 text-2xs font-semibold tracking-wider text-faint-foreground uppercase max-sm:sr-only">{t(GROUP_KEYS[group])}</h2>
                {items.map(section => (
                  <button
                    key={section.id}
                    type="button"
                    disabled={unsaved && selected?.id !== section.id}
                    aria-current={selected?.id === section.id ? 'page' : undefined}
                    className={cn(
                      'w-full rounded-xl px-2.5 py-2 text-start text-sm transition-all disabled:opacity-50 max-sm:my-0 max-sm:w-auto max-sm:py-1.5',
                      selected?.id === section.id
                        ? 'pill-active font-medium'
                        : 'text-muted-foreground hover:bg-accent-line/10 hover:text-foreground',
                    )}
                    onClick={() => open(section.id)}
                  >
                    {labelOf(section)}
                  </button>
                ))}
              </div>
            )
          })}
        </nav>
        <div className="min-w-0 overflow-y-auto px-7 py-6 max-sm:px-4 max-sm:py-4">
          <DialogTitle className="mb-6 pe-8 text-base font-semibold tracking-tight text-foreground">{selected ? labelOf(selected) : t('sectionGeneral')}</DialogTitle>
          {Content && <Content key={selected?.id} onUnsavedChange={setUnsaved} />}
        </div>
      </DialogContent>
    </Dialog>
  )
}
