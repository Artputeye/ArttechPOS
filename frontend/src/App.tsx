import { useCallback, useEffect, useState, type FormEvent } from 'react'
import { useTranslation } from 'react-i18next'
import {
  AuthApiError,
  changePassword,
  type AuthSession,
  type AuthUser,
  login,
  logout,
  refreshSession,
} from './auth/api'
import i18n, { type AppLanguage } from './i18n'
import { UserAdministration } from './features/users/UserAdministration'
import { BusinessSetup } from './features/business/BusinessSetup'
import { CatalogueManagement } from './features/catalogue/CatalogueManagement'
import { InventoryManagement } from './features/inventory/InventoryManagement'
import { SalesTerminal } from './features/sales/SalesTerminal'
import { TaxConfigurationPanel } from './features/tax/TaxConfigurationPanel'
import { OfflineDeviceManagement } from './features/offline/OfflineDeviceManagement'
import { OfflineSnapshotPanel } from './features/offline/OfflineSnapshotPanel'

type AuthStatus = 'checking' | 'anonymous' | 'authenticated'

function App() {
  const { t } = useTranslation()
  const activeLanguage: AppLanguage = i18n.language === 'th' ? 'th' : 'en'
  const [authStatus, setAuthStatus] = useState<AuthStatus>('checking')
  const [user, setUser] = useState<AuthUser | null>(null)
  const [accessToken, setAccessToken] = useState<string | null>(null)
  const [expiresAt, setExpiresAt] = useState<number | null>(null)
  const [username, setUsername] = useState('')
  const [password, setPassword] = useState('')
  const [isSubmitting, setIsSubmitting] = useState(false)
  const [errorMessage, setErrorMessage] = useState('')
  const [passwordFeedback, setPasswordFeedback] = useState('')
  const [currentPassword, setCurrentPassword] = useState('')
  const [newPassword, setNewPassword] = useState('')
  const [confirmPassword, setConfirmPassword] = useState('')
  const [passwordSubmitting, setPasswordSubmitting] = useState(false)

  useEffect(() => {
    document.title = t('app.name')
    document.documentElement.lang = activeLanguage
  }, [activeLanguage, t])

  const applySession = useCallback((session: AuthSession) => {
    setAccessToken(session.access_token)
    setUser(session.user)
    setExpiresAt(Date.now() + session.expires_in * 1000)
    setAuthStatus('authenticated')
    setErrorMessage('')
  }, [])

  useEffect(() => {
    let mounted = true
    void refreshSession()
      .then((session) => {
        if (mounted) applySession(session)
      })
      .catch((error: unknown) => {
        if (!mounted) return
        setAuthStatus('anonymous')
        if (!(error instanceof AuthApiError && error.status === 401)) {
          setErrorMessage('auth.sessionUnavailable')
        }
      })
    return () => {
      mounted = false
    }
  }, [applySession])

  useEffect(() => {
    if (authStatus !== 'authenticated' || !expiresAt) return
    const delay = Math.max(5_000, expiresAt - Date.now() - 60_000)
    const timer = window.setTimeout(() => {
      void refreshSession()
        .then(applySession)
        .catch(() => {
          setAccessToken(null)
          setUser(null)
          setExpiresAt(null)
          setAuthStatus('anonymous')
          setErrorMessage('auth.sessionExpired')
        })
    }, delay)
    return () => window.clearTimeout(timer)
  }, [applySession, authStatus, expiresAt])

  const changeLanguage = (language: AppLanguage) => {
    void i18n.changeLanguage(language)
  }

  const handleLogin = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault()
    setIsSubmitting(true)
    setErrorMessage('')
    try {
      const session = await login(username.trim(), password)
      applySession(session)
      setPassword('')
      setPasswordFeedback('')
    } catch (error) {
      if (error instanceof AuthApiError && error.status === 401) {
        setErrorMessage('auth.invalidCredentials')
      } else {
        setErrorMessage('auth.loginFailed')
      }
    } finally {
      setIsSubmitting(false)
    }
  }

  const handlePasswordChange = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault()
    setPasswordFeedback('')
    if (newPassword !== confirmPassword) {
      setPasswordFeedback('auth.passwordMismatch')
      return
    }
    if (!accessToken) return
    setPasswordSubmitting(true)
    try {
      await changePassword(accessToken, currentPassword, newPassword)
      setCurrentPassword('')
      setNewPassword('')
      setConfirmPassword('')
      setAccessToken(null)
      setUser(null)
      setExpiresAt(null)
      setAuthStatus('anonymous')
      setPasswordFeedback('auth.passwordChangedSignInAgain')
    } catch (error) {
      if (error instanceof AuthApiError && error.status === 401) {
        setPasswordFeedback('auth.currentPasswordInvalid')
      } else if (error instanceof AuthApiError && error.status === 400) {
        setPasswordFeedback('auth.passwordPolicy')
      } else {
        setPasswordFeedback('auth.passwordChangeFailed')
      }
    } finally {
      setPasswordSubmitting(false)
    }
  }
  const handleLogout = async () => {
    setIsSubmitting(true)
    try {
      await logout()
    } catch {
      setErrorMessage('auth.logoutFailed')
    } finally {
      setAccessToken(null)
      setUser(null)
      setExpiresAt(null)
      setAuthStatus('anonymous')
      setPassword('')
      setIsSubmitting(false)
    }
  }

  const languageButtonClass = (isActive: boolean) =>
    isActive
      ? 'rounded-md bg-white px-3 py-1.5 text-sm font-medium text-slate-900 shadow-sm ring-1 ring-slate-200'
      : 'rounded-md px-3 py-1.5 text-sm font-medium text-slate-500 transition-colors hover:text-slate-900'

  return (
    <div className="min-h-screen bg-slate-50 text-slate-900">
      <header className="border-b border-slate-200 bg-white">
        <div className="mx-auto flex h-18 max-w-7xl items-center justify-between px-5 sm:px-8">
          <a href="#home" className="text-lg font-bold tracking-[0.16em] text-slate-950">
            ARTTECH<span className="ml-1 font-medium tracking-normal text-slate-400">POS</span>
          </a>
          <div className="flex items-center gap-3">
            {user && (
              <span className="hidden text-sm text-slate-500 sm:inline">
                {user.display_name}
              </span>
            )}
            <div
              className="inline-flex rounded-lg border border-slate-200 bg-slate-50 p-1"
              role="group"
              aria-label={t('app.language')}
            >
              <button
                type="button"
                onClick={() => changeLanguage('en')}
                aria-pressed={activeLanguage === 'en'}
                className={languageButtonClass(activeLanguage === 'en')}
              >
                EN
              </button>
              <button
                type="button"
                onClick={() => changeLanguage('th')}
                aria-pressed={activeLanguage === 'th'}
                className={languageButtonClass(activeLanguage === 'th')}
              >
                TH
              </button>
            </div>
          </div>
        </div>
      </header>

      <main id="home" className="mx-auto flex min-h-[calc(100vh-4.5rem)] max-w-7xl items-center justify-center px-5 py-12 sm:px-8">
        {authStatus === 'checking' && (
          <div className="flex items-center gap-3 text-sm text-slate-500" role="status">
            <span className="h-5 w-5 animate-spin rounded-full border-2 border-slate-200 border-t-slate-700" />
            {t('auth.checkingSession')}
          </div>
        )}

        {authStatus === 'anonymous' && (
          <section className="w-full max-w-md rounded-2xl border border-slate-200 bg-white p-7 shadow-sm sm:p-9">
            <div className="mb-8">
              <p className="mb-3 text-xs font-semibold tracking-[0.2em] text-slate-400">
                {t('app.eyebrow')}
              </p>
              <h1 className="text-3xl font-semibold tracking-tight text-slate-950">
                {t('auth.welcomeBack')}
              </h1>
              <p className="mt-2 text-sm leading-6 text-slate-500">
                {t('auth.signInDescription')}
              </p>
            </div>

            {passwordFeedback && (
              <p className="mb-5 rounded-lg border border-emerald-200 bg-emerald-50 px-3.5 py-3 text-sm text-emerald-700" role="status">
                {t(passwordFeedback)}
              </p>
            )}
            <form className="space-y-5" onSubmit={handleLogin}>
              <div>
                <label htmlFor="username" className="mb-2 block text-sm font-medium text-slate-700">
                  {t('auth.username')}
                </label>
                <input
                  id="username"
                  name="username"
                  type="text"
                  autoComplete="username"
                  required
                  value={username}
                  onChange={(event) => setUsername(event.target.value)}
                  className="w-full rounded-lg border border-slate-300 bg-white px-3.5 py-3 text-sm outline-none transition focus:border-slate-500 focus:ring-4 focus:ring-slate-100"
                  placeholder={t('auth.usernamePlaceholder')}
                />
              </div>
              <div>
                <label htmlFor="password" className="mb-2 block text-sm font-medium text-slate-700">
                  {t('auth.password')}
                </label>
                <input
                  id="password"
                  name="password"
                  type="password"
                  autoComplete="current-password"
                  required
                  value={password}
                  onChange={(event) => setPassword(event.target.value)}
                  className="w-full rounded-lg border border-slate-300 bg-white px-3.5 py-3 text-sm outline-none transition focus:border-slate-500 focus:ring-4 focus:ring-slate-100"
                  placeholder={t('auth.passwordPlaceholder')}
                />
              </div>

              {errorMessage && (
                <p className="rounded-lg border border-rose-200 bg-rose-50 px-3.5 py-3 text-sm text-rose-700" role="alert">
                  {t(errorMessage)}
                </p>
              )}

              <button
                type="submit"
                disabled={isSubmitting || !username.trim() || !password}
                className="flex w-full items-center justify-center rounded-lg bg-slate-900 px-4 py-3 text-sm font-semibold text-white transition hover:bg-slate-700 disabled:cursor-not-allowed disabled:bg-slate-300"
              >
                {isSubmitting ? t('auth.signingIn') : t('auth.signIn')}
              </button>
            </form>
            <p className="mt-7 text-center text-xs leading-5 text-slate-400">
              {t('auth.secureSessionNote')}
            </p>
          </section>
        )}

        {authStatus === 'authenticated' && user && accessToken && (
          <section className="w-full max-w-3xl rounded-2xl border border-slate-200 bg-white p-7 shadow-sm sm:p-9">
            <div className="flex flex-wrap items-start justify-between gap-4">
              <div>
                <p className="mb-3 text-xs font-semibold tracking-[0.2em] text-slate-400">
                  {t('app.eyebrow')}
                </p>
                <h1 className="text-3xl font-semibold tracking-tight text-slate-950">
                  {t('auth.dashboardWelcome', { name: user.display_name })}
                </h1>
                <p className="mt-2 text-sm text-slate-500">{t('auth.signedInAs', { username: user.username })}</p>
              </div>
              <button
                type="button"
                onClick={() => void handleLogout()}
                disabled={isSubmitting}
                className="rounded-lg border border-slate-300 px-4 py-2.5 text-sm font-medium text-slate-700 transition hover:bg-slate-50 disabled:opacity-50"
              >
                {t('auth.signOut')}
              </button>
            </div>

            <div className="mt-9 grid gap-5 sm:grid-cols-2">
              <div className="rounded-xl bg-slate-50 p-5">
                <h2 className="text-sm font-semibold text-slate-800">{t('auth.roles')}</h2>
                <div className="mt-3 flex flex-wrap gap-2">
                  {user.roles.length > 0 ? user.roles.map((role) => (
                    <span key={role} className="rounded-full border border-slate-200 bg-white px-3 py-1 text-xs font-medium text-slate-700">
                      {role}
                    </span>
                  )) : <span className="text-sm text-slate-400">{t('auth.noRoles')}</span>}
                </div>
              </div>
              <div className="rounded-xl bg-slate-50 p-5">
                <h2 className="text-sm font-semibold text-slate-800">{t('auth.permissions')}</h2>
                <p className="mt-3 text-2xl font-semibold tabular-nums text-slate-950">
                  {user.permissions.length}
                </p>
                <p className="mt-1 text-xs text-slate-500">{t('auth.permissionsAssigned')}</p>
              </div>
            </div>

            <div className="mt-6 rounded-xl border border-slate-200 p-5">
              <div className="mb-4">
                <h2 className="text-sm font-semibold text-slate-900">{t('auth.changePassword')}</h2>
                {user.password_reset_required && (
                  <p className="mt-2 rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-sm text-amber-800" role="alert">
                    {t('auth.passwordResetRequired')}
                  </p>
                )}
              </div>
              <form className="grid gap-4 sm:grid-cols-2" onSubmit={handlePasswordChange}>
                <div>
                  <label htmlFor="current-password" className="mb-2 block text-sm font-medium text-slate-700">{t('auth.currentPassword')}</label>
                  <input id="current-password" type="password" autoComplete="current-password" required value={currentPassword} onChange={(event) => setCurrentPassword(event.target.value)} className="w-full rounded-lg border border-slate-300 px-3 py-2.5 text-sm outline-none focus:border-slate-500 focus:ring-4 focus:ring-slate-100" />
                </div>
                <div>
                  <label htmlFor="new-password" className="mb-2 block text-sm font-medium text-slate-700">{t('auth.newPassword')}</label>
                  <input id="new-password" type="password" autoComplete="new-password" minLength={12} maxLength={128} required value={newPassword} onChange={(event) => setNewPassword(event.target.value)} className="w-full rounded-lg border border-slate-300 px-3 py-2.5 text-sm outline-none focus:border-slate-500 focus:ring-4 focus:ring-slate-100" />
                </div>
                <div>
                  <label htmlFor="confirm-password" className="mb-2 block text-sm font-medium text-slate-700">{t('auth.confirmPassword')}</label>
                  <input id="confirm-password" type="password" autoComplete="new-password" minLength={12} maxLength={128} required value={confirmPassword} onChange={(event) => setConfirmPassword(event.target.value)} className="w-full rounded-lg border border-slate-300 px-3 py-2.5 text-sm outline-none focus:border-slate-500 focus:ring-4 focus:ring-slate-100" />
                </div>
                <div className="flex flex-col justify-end gap-3">
                  {passwordFeedback && <p className="text-sm text-rose-700" role="alert">{t(passwordFeedback)}</p>}
                  <button type="submit" disabled={passwordSubmitting || !currentPassword || !newPassword || !confirmPassword} className="rounded-lg bg-slate-900 px-4 py-2.5 text-sm font-semibold text-white transition hover:bg-slate-700 disabled:cursor-not-allowed disabled:bg-slate-300">
                    {passwordSubmitting ? t('auth.changingPassword') : t('auth.updatePassword')}
                  </button>
                </div>
              </form>
            </div>
            {user.permissions.includes('sales.read') && accessToken && !user.password_reset_required && (
              <SalesTerminal accessToken={accessToken} userId={user.id} canCreate={user.permissions.includes('sales.create')} canRefund={user.permissions.includes('sales.refund')} />
            )}
            {user.permissions.includes('tax.manage') && accessToken && !user.password_reset_required && (
              <TaxConfigurationPanel accessToken={accessToken} />
            )}
            {user.permissions.includes('business.read') && accessToken && !user.password_reset_required && (
              <BusinessSetup accessToken={accessToken} canUpdate={user.permissions.includes('business.update')} />
            )}
            {user.permissions.includes('users.read') && accessToken && !user.password_reset_required && (
              <UserAdministration accessToken={accessToken} />
            )}
            {user.permissions.includes('offline.devices.manage') && accessToken && !user.password_reset_required && (
              <OfflineDeviceManagement accessToken={accessToken} />
            )}
            {user.permissions.includes('offline.snapshot.issue') && accessToken && !user.password_reset_required && (
              <OfflineSnapshotPanel accessToken={accessToken} userId={user.id} />
            )}            {user.permissions.includes('catalogue.read') && accessToken && !user.password_reset_required && (
              <CatalogueManagement accessToken={accessToken} canManage={user.permissions.includes('catalogue.manage')} />
            )}
            {user.permissions.includes('inventory.read') && accessToken && !user.password_reset_required && (
              <InventoryManagement accessToken={accessToken} canManage={user.permissions.includes('inventory.manage')} />
            )}
            <div className="mt-6 rounded-xl border border-dashed border-slate-300 p-5">
              <p className="text-sm font-medium text-slate-700">{t('auth.foundationReady')}</p>
              <p className="mt-1 text-sm leading-6 text-slate-500">{t('auth.foundationDescription')}</p>
            </div>
          </section>
        )}
      </main>
    </div>
  )
}

export default App
