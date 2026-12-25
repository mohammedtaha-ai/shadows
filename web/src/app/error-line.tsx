// One job: one line saying why a call to the daemon failed, inline where it
// was made.

import {useEffect, useState} from 'react'
import { CircleAlert } from 'lucide-react'
import { ApiError } from '@/api/error'
import type { HeldBy } from '@/api/runs'
import { Ltr, useLocale, useMessages } from '@/i18n'
import { refusalSentence, type SaidError, sayError } from './error-sentences'
import { sharedMessages } from './shared-messages'

/** The sentence in the page's language, then the original under it, marked as such and left to right. */
function Said({ said: { sentence, code, original } }: { said: SaidError }) {
  const t = useMessages(sharedMessages)
  if (sentence === null) return <>{code !== null && <code className="me-1.5 font-mono">{code}</code>}<Ltr>{original}</Ltr></>
  return (
    <>
      <span className="block">{sentence}</span>
      <span className="mt-0.5 block break-words text-muted-foreground">
        {t('errorOriginal')} {code !== null && <><Ltr><code className="font-mono">{code}</code></Ltr>{' '}</>}<Ltr>{original}</Ltr>
      </span>
    </>
  )
}

/** Why Core refuses to run a task, as its answer about the task gives it: no failure, so no alert. */
export function RefusalReason({ code, reason, held }: { code: string | null; reason: string; held: HeldBy | null }) {
  const { locale } = useLocale()
  const sentence = refusalSentence(code, held, locale)
  // With the attempt named, the sentence says all the original does.
  if (held !== null && sentence !== null) return sentence
  return <Said said={{ sentence, code: null, original: reason }} />
}

export function ErrorLine({ error,onRetry }: { error: Error;onRetry?:()=>void }) {
  const t=useMessages(sharedMessages)
  const { locale } = useLocale()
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
  // The web knows these from the answer's shape, so its own words are the whole message.
  const own = timed && error instanceof ApiError
    ? error.method==='GET' ? t('timedOutGet') : t('timedOutWrite')
    : code==='REQUEST_BUSY' ? t('busy')
    : error instanceof ApiError && error.problem.kind === 'unreachable'
      ? t('daemonNotReachable')
      : null
  return (
    <p role="alert" className="flex items-start gap-2 text-xs text-destructive-foreground">
      <CircleAlert aria-hidden className="mt-px size-3.5 shrink-0" />
      <span className="min-w-0">
        {own === null ? <Said said={sayError(error, locale)} />
          : <>{code !== null && <code className="me-1.5 font-mono">{code}</code>}{own}</>}
      </span>
      {onRetry && <button type="button" disabled={!!delay && ready!==error} className="underline" onClick={onRetry}>{t('retry')}</button>}
    </p>
  )
}
