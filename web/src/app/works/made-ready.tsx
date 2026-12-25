// One job: that a result is the person's own, with their words and what git leaves out of it.

import { Hand } from 'lucide-react'
import type { MadeReady } from '@/api/works'
import { useMessages } from '@/i18n'
import { useMoment } from '../moment'
import { heldMessages } from './held-messages'
import { PathList } from './name-list'
import { reviewMessages } from './review-messages'

export function MadeReadyNote({ made, prefix, notTaken }: {
  made: MadeReady
  prefix: string
  notTaken: readonly string[]
}) {
  const t = useMessages(reviewMessages)
  const words = useMessages(heldMessages)
  const moment = useMoment()
  return (
    <div className="flex max-w-3xl items-start gap-2 text-sm">
      <Hand aria-hidden className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
      <div className="min-w-0 space-y-1.5">
        <p>{t('madeReady', { when: moment(made.at) })}</p>
        {made.words !== '' && <p>{t('madeReadyWords')} <bdi>{made.words}</bdi></p>}
        {notTaken.length > 0 && <div className="space-y-0.5 text-muted-foreground"><p>{t('notTaken')}</p><PathList label={words('filesLabel')} prefix={prefix} paths={notTaken} shown={4} /></div>}
      </div>
    </div>
  )
}
