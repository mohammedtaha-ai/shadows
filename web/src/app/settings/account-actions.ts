import { tr } from '@/i18n'
import type { AuthAction, AuthView } from '@/desktop'

type AccountAction = { action: AuthAction | 'cancel'; label: string; confirm?: string; danger?: boolean }

export function accountView(auth: AuthView | null, busy: boolean, loggingIn: boolean): { message: string; actions: AccountAction[] } {
  if (busy && loggingIn) return { message: tr('settings.finishSigningInInYourBrowser'), actions: [{ action: 'cancel', label: tr('settings.cancelSignIn') }] }
  const check: AccountAction = { action: 'status', label: tr('settings.checkAgain') }
  if (!auth) return { message: busy ? tr('settings.checkingYourAccount') : tr('settings.yourSessionCouldNotBeVerified'), actions: [check] }
  const login: AccountAction = { action: auth.hasEnrollment ? 'login' : 'enroll', label: tr('settings.signIn2') }
  switch (auth.state) {
    case 'signed_out': return { message: tr('settings.youAreNotSignedInEverythingWorks'), actions: [login] }
    case 'signed_in': return { message: tr('settings.signedIn'), actions: [
      { action: 'logout', label: tr('settings.signOut') },
      { action: 'logout_all', label: tr('settings.signOutAllSessions'), confirm: tr('settings.signOutAllBackendSessionsForThis') },
      { action: 'revoke_device', label: tr('settings.revokeThisDevice'), confirm: tr('settings.revokeThisDeviceRegistrationAndItsSessions'), danger: true },
    ] }
    case 'unavailable': return { message: tr('settings.theAccountServerIsUnavailableYourDevice'), actions: [check] }
    case 'verification_refused': return { message: tr('settings.yourSessionCouldNotBeVerified'), actions: [{ ...login, label: tr('settings.signInAgain') }, check] }
    case 'device_revoked': return { message: tr('settings.thisDeviceWasRevoked'), actions: [{ action: 'enroll', label: tr('settings.registerThisDeviceAgain') }] }
  }
}
