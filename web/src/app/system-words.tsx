// One job: what the system itself said of a failure, folded under the page's own sentence.
import { Ltr, useMessages } from '@/i18n'
import { sharedMessages } from './shared-messages'

export function SystemWords({ message }: { message: string }) {
  const t = useMessages(sharedMessages)
  if (message === '') return null
  return (
    <details className="text-xs text-muted-foreground">
      <summary className="w-fit cursor-pointer rounded-sm outline-none focus-visible:ring-2 focus-visible:ring-ring">{t('systemWords')}</summary>
      <p className="mt-1 font-mono break-words"><Ltr>{message}</Ltr></p>
    </details>
  )
}
