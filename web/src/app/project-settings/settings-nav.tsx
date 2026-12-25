import { cn } from 'cn'
import { type ProjectSettingsSearch, useChangeProjectSettings } from '@/app/navigation'
import { useMessages } from '@/i18n'
import { projectSettingsMessages } from './messages'

export type SettingsSection = NonNullable<ProjectSettingsSearch['section']>

const SECTIONS: { id: SettingsSection; label: 'sectionAgents' | 'sectionWork' | 'sectionPermissions' | 'sectionEnvironment' | 'sectionStructure' | 'sectionGeneral' | 'sectionModes' | 'sectionCode' }[] = [
  { id: 'agents', label: 'sectionAgents' },
  { id: 'work', label: 'sectionWork' },
  { id: 'permissions', label: 'sectionPermissions' },
  { id: 'environment', label: 'sectionEnvironment' },
  { id: 'structure', label: 'sectionStructure' },
  { id: 'general', label: 'sectionGeneral' },
  { id: 'modes', label: 'sectionModes' },
  { id: 'code', label: 'sectionCode' },
]

export function SettingsNav({ section }: { section: SettingsSection }) {
  const change = useChangeProjectSettings()
  const t = useMessages(projectSettingsMessages)
  return (
    <nav aria-label={t('navLabel')} className="flex flex-wrap gap-1 border-b border-border">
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
          {t(label)}
        </button>
      ))}
    </nav>
  )
}
