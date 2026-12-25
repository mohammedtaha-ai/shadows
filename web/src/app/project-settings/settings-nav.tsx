import { cn } from 'cn'
import { type ProjectSettingsSearch, useChangeProjectSettings } from '@/app/navigation'

export type SettingsSection = NonNullable<ProjectSettingsSearch['section']>

const SECTIONS: { id: SettingsSection; label: string }[] = [
  { id: 'agents', label: 'Agents' },
  { id: 'environment', label: 'Environment' },
  { id: 'branches', label: 'Branches' },
  { id: 'general', label: 'General' },
  { id: 'modes', label: 'Allowed modes' },
  { id: 'code', label: 'Code access' },
]

export function SettingsNav({ section }: { section: SettingsSection }) {
  const change = useChangeProjectSettings()
  return (
    <nav aria-label="Project settings sections" className="flex flex-wrap gap-1 border-b border-border">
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
