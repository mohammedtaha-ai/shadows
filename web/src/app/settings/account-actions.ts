import type { AuthAction, AuthView } from '@/desktop'
import { accountMessages } from './account-messages'

type AccountKey = keyof typeof accountMessages.en
type Translate = (key: AccountKey) => string
type AccountAction = { action: AuthAction | 'cancel'; label: string; confirm?: string; danger?: boolean }

const english: Translate = key => accountMessages.en[key]

/** Builds the account text through `t`; without one it is English. */
export function accountView(auth: AuthView | null, busy: boolean, loggingIn: boolean, t: Translate = english): { message: string; actions: AccountAction[] } {
  if (busy && loggingIn) return { message: t('finishSignIn'), actions: [{ action: 'cancel', label: t('cancelSignIn') }] }
  const check: AccountAction = { action: 'status', label: t('checkAgain') }
  if (!auth) return { message: busy ? t('checking') : t('notVerified'), actions: [check] }
  const login: AccountAction = { action: auth.hasEnrollment ? 'login' : 'enroll', label: t('signIn') }
  switch (auth.state) {
    case 'signed_out': return { message: t('signedOut'), actions: [login] }
    case 'signed_in': return { message: t('signedIn'), actions: [
      { action: 'logout', label: t('signOut') },
      { action: 'logout_all', label: t('signOutAll'), confirm: t('signOutAllConfirm') },
      { action: 'revoke_device', label: t('revokeDevice'), confirm: t('revokeDeviceConfirm'), danger: true },
    ] }
    case 'unavailable': return { message: t('unavailable'), actions: [check] }
    case 'verification_refused': return { message: t('notVerified'), actions: [{ ...login, label: t('signInAgain') }, check] }
    case 'device_revoked': return { message: t('deviceRevoked'), actions: [{ action: 'enroll', label: t('registerAgain') }] }
  }
}
