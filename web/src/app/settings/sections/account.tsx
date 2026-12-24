import { useEffect, useState } from 'react'
import { authAction, cancelLogin, type AuthAction, type AuthView } from '@/desktop'
import { Button } from '@/components/ui/button'
import { accountView } from '../account-actions'
import { Ltr, useMessages } from '@/i18n'
import { accountMessages } from '../account-messages'
import { capabilities } from '@/desktop'
import { YouCard } from '../you-card'

export function AccountSection() {
  return <div className="space-y-6"><YouCard />{capabilities.accountLogin && <NativeAccount />}</div>
}

function NativeAccount() {
  const t = useMessages(accountMessages)
  const [auth, setAuth] = useState<AuthView | null>(null)
  const [busy, setBusy] = useState(true)
  const [loggingIn, setLoggingIn] = useState(false)
  const [error, setError] = useState<string | null>(null)
  useEffect(() => {
    let active = true
    void authAction('status').then(view => { if (active) setAuth(view) })
      .catch(() => { if (active) setError(t('checkFailed')) })
      .finally(() => { if (active) setBusy(false) })
    return () => { active = false }
  }, [t])

  async function action(kind: AuthAction) {
    if (busy) return
    setBusy(true); setLoggingIn(kind === 'login' || kind === 'enroll'); setError(null)
    try { setAuth(await authAction(kind)) }
    catch { setError(t('actionFailed')) }
    finally { setBusy(false); setLoggingIn(false) }
  }
  const view = accountView(auth, busy, loggingIn, t)
  return (
    <section className="space-y-4" aria-label={t('accountState')}>
      <p role="status">{view.message}</p>
      {auth?.state === 'signed_in' && auth.principal && <p>{t('accountId')} <Ltr>{auth.principal.accountId}</Ltr></p>}
      <div className="space-y-3">
        {view.actions.map(item => (
          <div key={item.action} className={item.danger ? 'mt-6 border-t border-border pt-4' : undefined}>
            <Button type="button" variant={item.danger ? 'destructive' : 'outline'} disabled={busy && item.action !== 'cancel'} onClick={() => {
              if (item.action === 'cancel') { void cancelLogin().catch(() => setError(t('cancelFailed'))); return }
              if (!item.confirm || window.confirm(item.confirm)) void action(item.action)
            }}>{item.label}</Button>
          </div>
        ))}
      </div>
      {error && <p role="alert">{error}</p>}
      {auth?.providerLogout === 'pending' && <p>{t('providerLogoutPending')}</p>}
    </section>
  )
}
