// One job: saying why a group has no talk, in the place where a conversation offers one.
import { AudioLines } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { useMessages } from '@/i18n'
import { groupsMessages } from './messages'

export function NoTalkHere() {
  const t = useMessages(groupsMessages)
  return (
    <Popover>
      <PopoverTrigger render={<Button type="button" size="icon" variant="ghost" aria-label={t('noTalk')} title={t('noTalk')} className="rounded-xl text-faint-foreground" />}>
        <AudioLines aria-hidden />
      </PopoverTrigger>
      <PopoverContent side="top" align="end" className="w-80 max-w-[calc(100vw-1rem)] space-y-2">
        <p className="font-medium">{t('noTalk')}</p>
        <p className="text-muted-foreground">{t('noTalkWhy')}</p>
        <p className="text-muted-foreground">{t('noTalkInstead')}</p>
      </PopoverContent>
    </Popover>
  )
}
