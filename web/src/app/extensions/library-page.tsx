// One job: the page of what a person imported into Shadows for its agents.
import { tr } from '@/i18n'
import { PluginsSection } from './library'

export function LibraryPage() {
  return (
    <div className="flex-1 overflow-y-auto">
      <div className="mx-auto max-w-3xl space-y-6 px-4 py-6 sm:px-8 sm:py-8">
        <header className="space-y-1">
          <h1 className="text-xl font-semibold tracking-tight">{tr('extensions.shadowsLibrary')}</h1>
          <p className="text-sm text-muted-foreground">{tr('extensions.whatYouImportHereIsYoursTo')}</p>
        </header>
        <PluginsSection />
      </div>
    </div>
  )
}
