import { tr, word } from '@/i18n'
import { useRef, useState } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import { attemptFor } from '@/api/command-id'
import { RequestWait } from '../request-wait'
import { ApiError, uncertain } from '@/api/error'
import { changeNative, nativeReceipt, providerKey, reconcileNative, type NativeChange } from '@/api/native-changes'
import type { NativeCli, NativeDetail } from '@/api/native-extensions'
import { Download } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { previousChange, remember } from './change-attempt'

type Props = { cli: NativeCli; item: string; detail?: NativeDetail }
type Operation = 'submit' | 'check' | 'reconcile'

export function ChangeReview({ cli, item, detail }: Props) {
  const client = useQueryClient()
  const provider = cli === 'codex' ? 'Codex' : 'Claude Code'
  const [pending, setPending] = useState(() => previousChange(cli, item, detail?.profile_id))
  const [review, setReview] = useState<NativeDetail>()
  const [message, setMessage] = useState('')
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
          setMessage(tr('extensions.theResultIsNotConfirmedCheckingIts'))
          return nativeReceipt(cli,body.command_id)
        })
      if (receipt.command_id !== body.command_id || receipt.action !== body.action ||
          receipt.cli !== cli || receipt.item_key !== item) throw new Error('Unexpected receipt')
      const state = receipt.state
      if (state === 'unknown' || state === 'running') {
        setUnknown(state === 'unknown')
        setMessage(receipt.reason ?? (state === 'running' ? tr('extensions.changeInProgress') : tr('extensions.outcomeUnknown')))
        return
      }
      finish()
      if (state === 'failed') {
        setMessage(receipt.reason ?? tr('extensions.theProviderCouldNotCompleteThisChange'))
        return
      }
      setMessage(state === 'observed_present' ? tr('extensions.observedInstalledTheOriginalOutcomeIs')
        : state === 'observed_absent' ? tr('extensions.observedAbsentTheOriginalOutcomeIsUnknown')
        : body.action === 'install' ? tr('extensions.installedReviewAgentAccessBelow') : tr('extensions.removedFromTheProfile'))
      void client.invalidateQueries({ queryKey: providerKey(cli) })
    } catch (error) {
      const status = error instanceof ApiError && error.problem.kind !== 'unreachable' ? error.problem.status : 0
      if (operation === 'submit' && (status === 409 || status === 422)) {
        finish()
        setMessage(tr('extensions.reviewAgain') + ' ' + (error instanceof Error ? error.message : tr('extensions.theRequestChanged')))
        void client.invalidateQueries({ queryKey: providerKey(cli) })
      } else {
        const missing = operation === 'check' && status === 404
        setRetry(missing)
        setMessage(missing ? tr('extensions.receiptNotFoundTheOriginalRequestMay') : tr('extensions.couldNotVerifyTheOutcome'))
      }
    } finally { lock.current = false; setBusy(false) }
  }
  if (!pending && !message && !canReview && !review) return null
  return <section aria-label={tr('extensions.packageChange')} className="space-y-3 text-sm">
    <RequestWait pending={busy} requestKey={pending?.command_id ?? item}/>
    {message && <p role="status">{message}</p>}
    {temporary && pending && <p role="alert">{tr('extensions.recoveryIsLimitedToThisPageKeep')}</p>}
    {pending ? <div className="flex flex-wrap items-center gap-2">
      <span>{provider} · {word(pending.action)} · {busy ? tr('extensions.waitingForTheProvider') : tr('extensions.unconfirmed')}</span>
      <Button size="sm" disabled={busy} onClick={() => void send('check')}>{tr('extensions.checkStatus')}</Button>
      {unknown && <Button size="sm" disabled={busy} onClick={() => void send('reconcile')}>{tr('extensions.reconcile')}</Button>}
      {retry && detail?.profile_id === pending.expected_profile &&
        <Button size="sm" disabled={busy} onClick={() => void send('submit')}>{tr('extensions.retrySameRequest')}</Button>}
    </div> : review ? <div className="space-y-3" onKeyDown={e => { if (e.key === 'Escape') setReview(undefined) }}>
      <h3 className="text-base font-semibold break-words">{review.item.name} · {provider} / {review.profile_label}</h3>
      <p className="text-xs text-muted-foreground break-words">{review.item.marketplace} · {word(review.item.scope)} · {review.item.version ?? tr('extensions.versionUnknown')}</p>
      <p className="text-xs text-muted-foreground">{review.inventory === 'unknown' ? tr('extensions.componentInventoryUnavailable') :
        tr('extensions.includes', { components: review.components.map(c => c.name).join(', ') || tr('extensions.noListedComponents') })}</p>
      <p className="text-xs text-muted-foreground">{review.impact} {review.item.installed
        ? tr('extensions.removalCanAffectEveryProjectUsingThis')
        : tr('extensions.theProviderMayEnableThisPackageBy')}</p>
      {!current && <p role="alert">{tr('extensions.detailsChangedCancelAndReviewAgain')}</p>}
      <div className="flex flex-wrap justify-end gap-2">
        <Button variant="outline" onClick={() => setReview(undefined)}>{tr('extensions.cancel')}</Button>
        <Button autoFocus variant={review.item.installed ? 'destructive' : 'default'} className="font-semibold" disabled={!current || busy} onClick={() => void send('submit')}>
          {!review.item.installed && <Download aria-hidden />}
          {review.item.installed ? tr('extensions.removeFrom', { provider }) : tr('extensions.installIn', { provider })}
        </Button>
      </div>
    </div> : canReview && <Button variant={action === 'install' ? 'default' : 'outline'} onClick={() => { setMessage(''); setReview(detail) }}>
      {action === 'install' ? tr('extensions.reviewInstallation') : tr('extensions.reviewRemoval')}
    </Button>}
  </section>
}
