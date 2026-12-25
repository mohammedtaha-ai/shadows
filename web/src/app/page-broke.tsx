// One job: what stands in the place of a page that cannot be shown: it broke, or its address leads nowhere.

import { type ErrorComponentProps, Link } from '@tanstack/react-router'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { sharedMessages } from './shared-messages'
import { SystemWords } from './system-words'

/** The rest of the app stays around it. Loading it all again also brings a newer page after an upgrade. */
export function PageBroke({ error }: ErrorComponentProps) {
  const t = useMessages(sharedMessages)
  return (
    <div role="alert" className="mx-auto w-full max-w-2xl flex-1 space-y-3 p-6 text-sm md:p-8">
      <h1 className="text-base font-semibold">{t('pageBroke')}</h1>
      <p className="text-muted-foreground">{t('pageBrokeNext')}</p>
      <Button variant="outline" size="sm" onClick={() => window.location.reload()}>{t('pageLoadAgain')}</Button>
      <SystemWords message={error instanceof Error ? error.message : String(error)} />
    </div>
  )
}

export function NoSuchPage() {
  const t = useMessages(sharedMessages)
  return (
    <div className="mx-auto w-full max-w-2xl flex-1 space-y-3 p-6 text-sm md:p-8">
      <h1 className="text-base font-semibold">{t('noSuchPage')}</h1>
      <Link to="/" className="text-accent-line hover:underline">{t('toStart')}</Link>
    </div>
  )
}
