// One job: one line saying why a call to the daemon failed, inline where it
// was made.

import { tr, trIfKnown, said } from '@/i18n'
import {useEffect, useState} from 'react'
import { CircleAlert } from 'lucide-react'
import { ApiError } from '@/api/error'

export function ErrorLine({ error,onRetry }: { error: Error;onRetry?:()=>void }) {
  const [ready,setReady]=useState<Error|null>(null)
  const delay=error instanceof ApiError ? error.retryAfterMs : undefined
  useEffect(()=>{
    if(!delay) return
    const timer=setTimeout(()=>setReady(error),delay)
    return ()=>clearTimeout(timer)
  },[error,delay])
  if(error.name==='AbortError') return null
  const code =
    error instanceof ApiError && error.problem.kind === 'daemon' ? error.problem.code : null
  const timed=error instanceof ApiError && (error.problem.kind==='timeout'||code==='REQUEST_TIMEOUT')
  const message = timed && error instanceof ApiError
    ? error.method==='GET' ? tr('common.theRequestTimedOutTryAgain') : tr('common.resultUnknownCheckTheCurrentStateBefore')
    : code==='REQUEST_BUSY' ? tr('common.shadowsIsBusy')
    : error instanceof ApiError && error.problem.kind === 'unreachable'
      ? tr('common.theDaemonIsNotReachable')
      : (code !== null ? trIfKnown('errors', code) : undefined) ?? said(error.message)
  return (
    <p role="alert" className="flex items-start gap-2 text-xs text-destructive-foreground">
      <CircleAlert aria-hidden className="mt-px size-3.5 shrink-0" />
      <span>
        {code !== null && <code className="me-1.5 font-mono">{code}</code>}
        {message}
        {/* Core's own words say which one, where the sentence above cannot. */}
        {message !== error.message && code !== null && trIfKnown('errors', code) !== undefined && error.message !== '' &&
          <span dir="auto" className="block opacity-75">{error.message}</span>}
      </span>
      {onRetry && <button type="button" disabled={!!delay && ready!==error} className="underline" onClick={onRetry}>{tr('common.retry')}</button>}
    </p>
  )
}
