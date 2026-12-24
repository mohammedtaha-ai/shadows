import { useEffect, useState } from 'react'
import { useMessages } from '@/i18n'
import { sharedMessages } from './shared-messages'

export function RequestWait({pending,requestKey}: {pending:boolean; requestKey:string}) {
  return pending ? <WaitingHint key={requestKey} /> : null
}

function WaitingHint() {
  const t = useMessages(sharedMessages)
  const [shown, setShown] = useState(false)
  useEffect(() => {
    const id = setTimeout(() => setShown(true), 10_000)
    return () => clearTimeout(id)
  }, [])
  return shown ? <span className="text-xs text-muted-foreground" role="status">{t('stillWaiting')}</span> : null
}
