// One job: the button beside what works.
import { Square } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { stopAllMessages } from './messages'
import { useStopAll } from './stop-all-context'

export function StopAllButton() {
  const t = useMessages(stopAllMessages)
  const open = useStopAll()
  return open !== null && <Button type="button" size="sm" variant="ghost" data-stop-all onClick={open}><Square aria-hidden />{t('stopAll')}</Button>
}
