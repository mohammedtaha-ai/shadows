import { tr } from '@/i18n'
import { cn } from 'cn'
import { type ProjectSettingsSearch, useChangeProjectSettings } from '@/app/navigation'

export type SettingsSection = NonNullable<ProjectSettingsSearch['section']>

const SECTIONS: { id: SettingsSection; label: string }[] = [
  { id: 'agents', label: tr('projectSettings.agents') },
  { id: 'environment', label: tr('projectSettings.environment') },
  { id: 'branches', label: tr('projectSettings.branches') },
  { id: 'general', label: tr('projectSettings.general') },
  { id: 'modes', label: tr('projectSettings.allowedModes') },
  { id: 'code', label: tr('projectSettings.codeAccess') },
]

export function SettingsNav({ section }: { section: SettingsSection }) {
  const change = useChangeProjectSettings()
  return (
    <nav aria-label={tr('projectSettings.projectSettingsSections')} className="flex flex-wrap gap-1 border-b border-border">
      {SECTIONS.map(({ id, label }) => (
        <button
          key={id}
          type="button"
          aria-current={section === id ? 'page' : undefined}
          onClick={() => change({ section: id })}
          className={cn(
            '-mb-px border-b-2 px-3 py-2 text-sm outline-none focus-visible:ring-3 focus-visible:ring-ring/50',
            section === id ? 'border-foreground font-medium' : 'border-transparent text-muted-foreground hover:text-foreground',
          )}
        >
          {label}
        </button>
      ))}
    </nav>
  )
}
