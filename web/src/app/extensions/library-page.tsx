// One job: the page of what a person imported into Shadows for its agents.
import { PluginsSection } from './library'
import { useMessages } from '@/i18n'
import { extensionMessages } from './messages'

export function LibraryPage() {
  const t = useMessages(extensionMessages)
  return (
    <div className="flex-1 overflow-y-auto">
      <div className="mx-auto max-w-3xl space-y-6 px-4 py-6 sm:px-8 sm:py-8">
        <header className="space-y-1">
          <h1 className="text-xl font-semibold tracking-tight">{t('libraryTitle')}</h1>
          <p className="text-sm text-muted-foreground">{t('libraryAbout')}</p>
        </header>
        <PluginsSection />
      </div>
    </div>
  )
}
