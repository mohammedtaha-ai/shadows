import { useRef, useState, type ReactNode } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import { attemptFor } from '@/api/command-id'
import { RequestWait } from '../request-wait'
import { ApiError, uncertain } from '@/api/error'
import { changeNative, nativeReceipt, providerKey, reconcileNative, type NativeChange } from '@/api/native-changes'
import type { NativeCli, NativeDetail } from '@/api/native-extensions'
import { Download } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { previousChange, remember } from './change-attempt'
import { Ltr, useMessages } from '@/i18n'
import { useCoreWords } from '../core-words'
import { extensionMessages } from './messages'

type Props = { cli: NativeCli; item: string; detail?: NativeDetail }
type Operation = 'submit' | 'check' | 'reconcile'

export function ChangeReview({ cli, item, detail }: Props) {
  const client = useQueryClient()
  const t = useMessages(extensionMessages)
  const core = useCoreWords()
  const provider = cli === 'codex' ? 'Codex' : 'Claude Code'
  const [pending, setPending] = useState(() => previousChange(cli, item, detail?.profile_id))
  const [review, setReview] = useState<NativeDetail>()
  const [message, setMessage] = useState<ReactNode>('')
  const [retry, setRetry] = useState(false)
  const [unknown, setUnknown] = useState(false)
  const [temporary, setTemporary] = useState(false)
  const [busy, setBusy] = useState(false)
  const lock = useRef(false)
  const action = detail?.item.installed ? 'remove' : 'install'
  const canReview = detail && detail.item.key === item && detail.actions.includes(action) &&
    detail.item.availability !== 'setup_required'
  const current = review && canReview && review.profile_id === detail.profile_id &&
    review.item.revision === detail.item.revision && review.item.installed === detail.item.installed
  const send = async (operation: Operation) => {
    if (lock.current) return
    const body = pending ?? (current && review ? {
      command_id: attemptFor(null, review.item).commandId, item_key: item, action,
      expected_profile: review.profile_id, expected_revision: review.item.revision,
    } as NativeChange : null)
    if (!body) return
    lock.current = true
    setBusy(true)
    setReview(undefined)
    setPending(body)
    setTemporary(!remember(cli, body))
    setMessage('')
    setRetry(false)
    setUnknown(false)
    const finish = () => { remember(cli, body, true); setPending(null) }
    try {
      const receipt = operation === 'check' ? await nativeReceipt(cli, body.command_id)
        : operation === 'reconcile' ? await reconcileNative(cli, body.command_id, crypto.randomUUID())
        : await changeNative(cli, body).catch(error=>{
          if(!uncertain(error)) throw error
          setMessage(t('checkingStatus'))
          return nativeReceipt(cli,body.command_id)
        })
      if (receipt.command_id !== body.command_id || receipt.action !== body.action ||
          receipt.cli !== cli || receipt.item_key !== item) throw new Error('Unexpected receipt')
      const state = receipt.state
      if (state === 'unknown' || state === 'running') {
        setUnknown(state === 'unknown')
        setMessage(receipt.reason != null ? <bdi>{core.why(receipt.reason)}</bdi> : state === 'running' ? t('changeInProgress') : t('outcomeUnknown'))
        return
      }
      finish()
      if (state === 'failed') {
        setMessage(receipt.reason != null ? <bdi>{core.why(receipt.reason)}</bdi> : t('providerFailed'))
        return
      }
      setMessage(state === 'observed_present' ? t('observedInstalled')
        : state === 'observed_absent' ? t('observedAbsent')
        : body.action === 'install' ? t('installedReview') : t('removedFromProfile'))
      void client.invalidateQueries({ queryKey: providerKey(cli) })
    } catch (error) {
      const status = error instanceof ApiError && error.problem.kind !== 'unreachable' ? error.problem.status : 0
      if (operation === 'submit' && (status === 409 || status === 422)) {
        finish()
        setMessage(<>{t('reviewAgain')} {error instanceof Error ? <Ltr>{error.message}</Ltr> : t('requestChanged')}</>)
        void client.invalidateQueries({ queryKey: providerKey(cli) })
      } else {
        const missing = operation === 'check' && status === 404
        setRetry(missing)
        setMessage(missing ? t('receiptNotFound') : t('couldNotVerify'))
      }
    } finally { lock.current = false; setBusy(false) }
  }
  if (!pending && !message && !canReview && !review) return null
  return <section aria-label={t('packageChange')} className="space-y-3 text-sm">
    <RequestWait pending={busy} requestKey={pending?.command_id ?? item}/>
    {message && <p role="status">{message}</p>}
    {temporary && pending && <p role="alert">{t('recoveryLimited')}</p>}
    {pending ? <div className="flex flex-wrap items-center gap-2">
      <span>{provider} · <Ltr>{pending.action}</Ltr> · {busy ? t('waitingProvider') : t('unconfirmed')}</span>
      <Button size="sm" disabled={busy} onClick={() => void send('check')}>{t('checkStatus')}</Button>
      {unknown && <Button size="sm" disabled={busy} onClick={() => void send('reconcile')}>{t('reconcile')}</Button>}
      {retry && detail?.profile_id === pending.expected_profile &&
        <Button size="sm" disabled={busy} onClick={() => void send('submit')}>{t('retrySame')}</Button>}
    </div> : review ? <div className="space-y-3" onKeyDown={e => { if (e.key === 'Escape') setReview(undefined) }}>
      <h3 className="text-base font-semibold break-words">{review.item.name} · {provider} / {review.profile_label}</h3>
      <p className="text-xs text-muted-foreground break-words">{review.item.marketplace} · <Ltr>{review.item.scope}</Ltr> · {review.item.version ?? t('versionUnknown')}</p>
      <p className="text-xs text-muted-foreground">{review.inventory === 'unknown' ? t('inventoryUnknownLine') :
        t('includes', { names: review.components.map(c => c.name).join(', ') || t('noListedComponents') })}</p>
      <p className="text-xs text-muted-foreground">{review.impact} {review.item.installed
        ? t('removalAffects')
        : t('mayEnableDefault')}</p>
      {!current && <p role="alert">{t('detailsChanged')}</p>}
      <div className="flex flex-wrap justify-end gap-2">
        <Button variant="outline" onClick={() => setReview(undefined)}>{t('cancel')}</Button>
        <Button autoFocus variant={review.item.installed ? 'destructive' : 'default'} className="font-semibold" disabled={!current || busy} onClick={() => void send('submit')}>
          {!review.item.installed && <Download aria-hidden />}
          {review.item.installed ? t('removeFrom', { provider }) : t('installIn', { provider })}
        </Button>
      </div>
    </div> : canReview && <Button variant={action === 'install' ? 'default' : 'outline'} onClick={() => { setMessage(''); setReview(detail) }}>
      {action === 'install' ? t('reviewInstallation') : t('reviewRemoval')}
    </Button>}
  </section>
}
