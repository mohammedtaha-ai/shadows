import { tr } from '@/i18n'
import { useEffect, useState } from 'react'

export function RequestWait({pending,requestKey}: {pending:boolean; requestKey:string}) {
  return pending ? <WaitingHint key={requestKey} /> : null
}

function WaitingHint() {
  const [shown, setShown] = useState(false)
  useEffect(() => {
    const id = setTimeout(() => setShown(true), 10_000)
    return () => clearTimeout(id)
  }, [])
  return shown ? <span className="text-xs text-muted-foreground" role="status">{tr('common.stillWaiting')}</span> : null
}
