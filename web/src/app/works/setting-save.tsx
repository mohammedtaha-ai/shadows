// One job: the foot of a form of settings: saving it, going back to what is saved, and how the saving went.

import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { settingsMessages } from './settings-messages'

export function SettingSave({ label, changed, valid = true, command, onDrop }: {
  label: 'saveRules' | 'saveCopies'
  changed: boolean
  valid?: boolean
  command: { pending: boolean; error: Error | null; answer: unknown }
  onDrop: () => void
}) {
  const t = useMessages(settingsMessages)
  const { pending, error, answer } = command
  return (
    <div className="space-y-2">
      <div className="flex flex-wrap items-center gap-2">
        <Button type="submit" disabled={!changed || !valid || pending}>{t(pending ? 'saving' : label)}</Button>
        {changed && !pending && <Button type="button" variant="ghost" onClick={onDrop}>{t('drop')}</Button>}
        <span role="status" className="text-xs text-muted-foreground">{pending ? '' : changed ? t('unsaved') : answer !== undefined && t('saved')}</span>
      </div>
      {error !== null && !pending && <ErrorLine error={error} />}
    </div>
  )
}
