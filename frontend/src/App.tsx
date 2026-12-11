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
import { CustomerDisplay } from './features/sales/CustomerDisplay'
import { TaxConfigurationPanel } from './features/tax/TaxConfigurationPanel'
import { PromotionManagement } from './features/promotions/PromotionManagement'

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
  const [showPassword, setShowPassword] = useState(false)
  const [isSubmitting, setIsSubmitting] = useState(false)
  const [errorMessage, setErrorMessage] = useState('')
  const [passwordFeedback, setPasswordFeedback] = useState('')
  const [currentPassword, setCurrentPassword] = useState('')
  const [newPassword, setNewPassword] = useState('')
  const [confirmPassword, setConfirmPassword] = useState('')
  const [passwordSubmitting, setPasswordSubmitting] = useState(false)
  const [currentPath, setCurrentPath] = useState(() => window.location.pathname)

  const navigate = (path: string) => {
    if (window.location.pathname !== path) window.history.pushState({}, '', path)
    setCurrentPath(path)
  }

  useEffect(() => {
    const syncPath = () => setCurrentPath(window.location.pathname)
    window.addEventListener('popstate', syncPath)
    return () => window.removeEventListener('popstate', syncPath)
  }, [])

  useEffect(() => {
    if (authStatus === 'authenticated' && user?.password_reset_required && currentPath !== '/settings/account') {
      navigate('/settings/account')
    }
  }, [authStatus, currentPath, user])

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

  if (currentPath === '/customer-display') return <CustomerDisplay />

  return (
    <div className="min-h-screen bg-[#f4f6f8] text-slate-900">
      <header className="sticky top-0 z-30 border-b border-slate-200 bg-white/95 shadow-sm backdrop-blur">
        <div className="mx-auto flex h-18 max-w-7xl items-center justify-between px-5 sm:px-8">
          <a href="/dashboard" onClick={(event) => { event.preventDefault(); navigate('/dashboard') }} className="text-lg font-extrabold tracking-[0.16em] text-orange-600">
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
                EN · English
              </button>
              <button
                type="button"
                onClick={() => changeLanguage('th')}
                aria-pressed={activeLanguage === 'th'}
                className={languageButtonClass(activeLanguage === 'th')}
              >
                TH · ไทย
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
                  className="w-full rounded-lg border border-slate-300 bg-white px-3.5 py-3 text-sm outline-none transition focus:border-orange-400 focus:ring-4 focus:ring-orange-100"
                  placeholder={t('auth.usernamePlaceholder')}
                />
              </div>
              <div>
                <label htmlFor="password" className="mb-2 block text-sm font-medium text-slate-700">
                  {t('auth.password')}
                </label>
                <div className="relative">
                  <input
                    id="password"
                    name="password"
                    type={showPassword ? 'text' : 'password'}
                    autoComplete="current-password"
                    required
                    value={password}
                    onChange={(event) => setPassword(event.target.value)}
                    className="w-full rounded-lg border border-slate-300 bg-white px-3.5 py-3 pr-12 text-sm outline-none transition focus:border-orange-400 focus:ring-4 focus:ring-orange-100"
                    placeholder={t('auth.passwordPlaceholder')}
                  />
                  <button
                    type="button"
                    onClick={() => setShowPassword((visible) => !visible)}
                    aria-label={showPassword ? t('auth.hidePassword') : t('auth.showPassword')}
                    aria-pressed={showPassword}
                    className="absolute inset-y-0 right-0 inline-flex w-11 items-center justify-center rounded-r-lg text-slate-500 transition hover:text-slate-950 focus:outline-none focus:ring-2 focus:ring-inset focus:ring-slate-400"
                    title={showPassword ? t('auth.hidePassword') : t('auth.showPassword')}
                  >
                    {showPassword ? (
                      <svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" className="h-5 w-5">
                        <path d="M3 3l18 18" />
                        <path d="M10.6 10.6a2 2 0 0 0 2.8 2.8" />
                        <path d="M9.9 5.2A10.8 10.8 0 0 1 12 5c5 0 8.5 4.5 9.5 7-.4 1-1.2 2.1-2.3 3.2" />
                        <path d="M6.2 6.2C3.9 7.7 2.7 10 2.5 12c1 2.5 4.5 7 9.5 7 1.1 0 2.1-.2 3-.6" />
                      </svg>
                    ) : (
                      <svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" className="h-5 w-5">
                        <path d="M2.5 12s3.5-7 9.5-7 9.5 7 9.5 7-3.5 7-9.5 7-9.5-7-9.5-7Z" />
                        <circle cx="12" cy="12" r="3" />
                      </svg>
                    )}
                  </button>
                </div>
              </div>

              {errorMessage && (
                <p className="rounded-lg border border-rose-200 bg-rose-50 px-3.5 py-3 text-sm text-rose-700" role="alert">
                  {t(errorMessage)}
                </p>
              )}

              <button
                type="submit"
                disabled={isSubmitting || !username.trim() || !password}
                className="flex w-full items-center justify-center rounded-lg bg-slate-900 px-4 py-3 text-sm font-semibold text-white transition hover:bg-orange-600 disabled:cursor-not-allowed disabled:bg-slate-300"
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
          <section className="w-full">
            <div className="mx-auto max-w-7xl">
              <div className="mb-6 flex flex-wrap items-center justify-between gap-4">
                <div>
                  <p className="text-xs font-semibold tracking-[0.18em] text-slate-400">ARTTECH POS</p>
                  <h1 className="mt-1 text-2xl font-semibold tracking-tight text-slate-950">
                    {currentPath === '/pos' ? t('sales.title') :
                      currentPath.startsWith('/settings/') ? (activeLanguage === 'th' ? 'ตั้งค่า' : 'Settings') :
                      t('auth.dashboardWelcome', { name: user.display_name })}
                  </h1>
                  <p className="mt-1 text-sm text-slate-500">{t('auth.signedInAs', { username: user.username })}</p>
                </div>
                <button
                  type="button"
                  onClick={() => void handleLogout()}
                  disabled={isSubmitting}
                  className="rounded-lg border border-slate-300 bg-white px-4 py-2.5 text-sm font-medium text-slate-700 transition hover:bg-slate-50 disabled:opacity-50"
                >
                  {t('auth.signOut')}
                </button>
              </div>

              <div className="grid items-start gap-6 lg:grid-cols-[230px_minmax(0,1fr)]">
                <aside className="rounded-2xl border border-slate-200 bg-white p-3 shadow-sm">
                  <nav aria-label={activeLanguage === 'th' ? 'เมนูหลัก' : 'Main navigation'} className="flex gap-1 overflow-x-auto lg:flex-col lg:overflow-visible">
                    <p className="hidden px-3 pb-2 pt-1 text-[11px] font-semibold uppercase tracking-wider text-slate-400 lg:block">
                      {activeLanguage === 'th' ? 'พื้นที่ทำงาน' : 'Workspace'}
                    </p>
                    <a href="/dashboard" onClick={(event) => { event.preventDefault(); navigate('/dashboard') }}
                      aria-current={currentPath === '/' || currentPath === '/dashboard' ? 'page' : undefined}
                      className={`shrink-0 rounded-lg px-3 py-2.5 text-sm font-medium transition ${currentPath === '/' || currentPath === '/dashboard' ? 'bg-orange-500 text-white' : 'text-slate-600 hover:bg-slate-100'}`}>
                      {activeLanguage === 'th' ? 'ภาพรวม' : 'Overview'}
                    </a>
                    {user.permissions.includes('sales.read') && (
                      <a href="/pos" onClick={(event) => { event.preventDefault(); navigate('/pos') }}
                        aria-current={currentPath === '/pos' ? 'page' : undefined}
                        className={`shrink-0 rounded-lg px-3 py-2.5 text-sm font-medium transition ${currentPath === '/pos' ? 'bg-orange-500 text-white' : 'text-slate-600 hover:bg-slate-100'}`}>
                        {activeLanguage === 'th' ? 'ขายหน้าร้าน' : 'Point of sale'}
                      </a>
                    )}
                    <p className="hidden px-3 pb-1 pt-4 text-[11px] font-semibold uppercase tracking-wider text-slate-400 lg:block">
                      {activeLanguage === 'th' ? 'การตั้งค่า' : 'Settings'}
                    </p>
                    <div className="hidden h-px bg-slate-100 lg:block" />
                    <a href="/settings/account" onClick={(event) => { event.preventDefault(); navigate('/settings/account') }}
                      aria-current={currentPath === '/settings/account' ? 'page' : undefined}
                      className={`shrink-0 rounded-lg px-3 py-2.5 text-sm font-medium transition ${currentPath === '/settings/account' ? 'bg-orange-500 text-white' : 'text-slate-600 hover:bg-slate-100'}`}>
                      {activeLanguage === 'th' ? 'บัญชีของฉัน' : 'My account'}
                    </a>
                    {user.permissions.includes('business.read') && (
                      <a href="/settings/business" onClick={(event) => { event.preventDefault(); navigate('/settings/business') }}
                        aria-current={currentPath === '/settings/business' ? 'page' : undefined}
                        className={`shrink-0 rounded-lg px-3 py-2.5 text-sm font-medium transition ${currentPath === '/settings/business' ? 'bg-orange-500 text-white' : 'text-slate-600 hover:bg-slate-100'}`}>
                        {activeLanguage === 'th' ? 'กิจการและสาขา' : 'Business & branch'}
                      </a>
                    )}
                    {user.permissions.includes('tax.manage') && (
                      <a href="/settings/tax" onClick={(event) => { event.preventDefault(); navigate('/settings/tax') }}
                        aria-current={currentPath === '/settings/tax' ? 'page' : undefined}
                        className={`shrink-0 rounded-lg px-3 py-2.5 text-sm font-medium transition ${currentPath === '/settings/tax' ? 'bg-orange-500 text-white' : 'text-slate-600 hover:bg-slate-100'}`}>
                        {activeLanguage === 'th' ? 'ภาษี' : 'Tax'}
                      </a>
                    )}
                    {user.permissions.includes('promotions.read') && (
                      <a href="/settings/promotions" onClick={(event) => { event.preventDefault(); navigate('/settings/promotions') }}
                        aria-current={currentPath === '/settings/promotions' ? 'page' : undefined}
                        className={`shrink-0 rounded-lg px-3 py-2.5 text-sm font-medium transition ${currentPath === '/settings/promotions' ? 'bg-orange-500 text-white' : 'text-slate-600 hover:bg-slate-100'}`}>
                        {activeLanguage === 'th' ? 'โปรโมชั่น' : 'Promotions'}
                      </a>
                    )}
                    {user.permissions.includes('users.read') && (
                      <a href="/settings/users" onClick={(event) => { event.preventDefault(); navigate('/settings/users') }}
                        aria-current={currentPath === '/settings/users' ? 'page' : undefined}
                        className={`shrink-0 rounded-lg px-3 py-2.5 text-sm font-medium transition ${currentPath === '/settings/users' ? 'bg-orange-500 text-white' : 'text-slate-600 hover:bg-slate-100'}`}>
                        {activeLanguage === 'th' ? 'ผู้ใช้งาน' : 'Staff'}
                      </a>
                    )}
                    {user.permissions.includes('catalogue.read') && (
                      <a href="/settings/catalogue" onClick={(event) => { event.preventDefault(); navigate('/settings/catalogue') }}
                        aria-current={currentPath === '/settings/catalogue' ? 'page' : undefined}
                        className={`shrink-0 rounded-lg px-3 py-2.5 text-sm font-medium transition ${currentPath === '/settings/catalogue' ? 'bg-orange-500 text-white' : 'text-slate-600 hover:bg-slate-100'}`}>
                        {activeLanguage === 'th' ? 'สินค้า' : 'Catalogue'}
                      </a>
                    )}
                    {user.permissions.includes('inventory.read') && (
                      <a href="/settings/inventory" onClick={(event) => { event.preventDefault(); navigate('/settings/inventory') }}
                        aria-current={currentPath === '/settings/inventory' ? 'page' : undefined}
                        className={`shrink-0 rounded-lg px-3 py-2.5 text-sm font-medium transition ${currentPath === '/settings/inventory' ? 'bg-orange-500 text-white' : 'text-slate-600 hover:bg-slate-100'}`}>
                        {activeLanguage === 'th' ? 'คลังสินค้า' : 'Inventory'}
                      </a>
                    )}
                  </nav>
                </aside>

                <div className="min-w-0">
                  {(currentPath === '/' || currentPath === '/dashboard') && (
                    <div className="space-y-5">
                      <div className="grid gap-4 sm:grid-cols-2">
                        <div className="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
                          <p className="text-sm font-medium text-slate-500">{t('auth.roles')}</p>
                          <div className="mt-3 flex flex-wrap gap-2">
                            {user.roles.length > 0 ? user.roles.map((role) => (
                              <span key={role} className="rounded-full border border-slate-200 bg-slate-50 px-3 py-1 text-xs font-medium text-slate-700">{role}</span>
                            )) : <span className="text-sm text-slate-400">{t('auth.noRoles')}</span>}
                          </div>
                        </div>
                        <div className="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
                          <p className="text-sm font-medium text-slate-500">{t('auth.permissions')}</p>
                          <p className="mt-2 text-3xl font-semibold tabular-nums text-slate-950">{user.permissions.length}</p>
                          <p className="mt-1 text-xs text-slate-500">{t('auth.permissionsAssigned')}</p>
                        </div>
                      </div>
                      <div className="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
                        <h2 className="font-semibold text-slate-900">{activeLanguage === 'th' ? 'เริ่มต้นใช้งาน' : 'Quick access'}</h2>
                        <p className="mt-1 text-sm text-slate-500">{activeLanguage === 'th' ? 'เลือกเมนูด้านซ้ายเพื่อเปิดหน้าทำงานหรือการตั้งค่าเฉพาะส่วน' : 'Choose a section from the sidebar to open a focused workspace.'}</p>
                        <div className="mt-4 flex flex-wrap gap-2">
                          {user.permissions.includes('sales.read') && <button onClick={() => navigate('/pos')} className="rounded-lg bg-slate-900 px-4 py-2 text-sm font-medium text-white hover:bg-orange-600">{activeLanguage === 'th' ? 'เปิดหน้าขาย' : 'Open POS'}</button>}
                          <button onClick={() => navigate('/settings/account')} className="rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50">{activeLanguage === 'th' ? 'ตั้งค่าบัญชี' : 'Account settings'}</button>
                        </div>
                      </div>
                    </div>
                  )}

                  {currentPath === '/settings/account' && (
                    <div className="space-y-5">
                      <div className="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
                        <h2 className="text-lg font-semibold text-slate-950">{activeLanguage === 'th' ? 'ข้อมูลบัญชี' : 'Account information'}</h2>
                        <dl className="mt-4 grid gap-4 sm:grid-cols-2">
                          <div><dt className="text-xs text-slate-500">{activeLanguage === 'th' ? 'ชื่อที่แสดง' : 'Display name'}</dt><dd className="mt-1 text-sm font-medium">{user.display_name}</dd></div>
                          <div><dt className="text-xs text-slate-500">Username</dt><dd className="mt-1 text-sm font-medium">{user.username}</dd></div>
                          <div><dt className="text-xs text-slate-500">{t('auth.roles')}</dt><dd className="mt-1 text-sm font-medium">{user.roles.join(', ') || '—'}</dd></div>
                        </dl>
                      </div>
                      <div className="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
                        <div className="mb-4">
                          <h2 className="text-lg font-semibold text-slate-950">{t('auth.changePassword')}</h2>
                          {user.password_reset_required && <p className="mt-2 rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-sm text-amber-800" role="alert">{t('auth.passwordResetRequired')}</p>}
                        </div>
                        <form className="grid gap-4 sm:grid-cols-2" onSubmit={handlePasswordChange}>
                          <div><label htmlFor="current-password" className="mb-2 block text-sm font-medium text-slate-700">{t('auth.currentPassword')}</label><input id="current-password" type="password" autoComplete="current-password" required value={currentPassword} onChange={(event) => setCurrentPassword(event.target.value)} className="w-full rounded-lg border border-slate-300 px-3 py-2.5 text-sm outline-none focus:border-orange-400 focus:ring-4 focus:ring-orange-100" /></div>
                          <div><label htmlFor="new-password" className="mb-2 block text-sm font-medium text-slate-700">{t('auth.newPassword')}</label><input id="new-password" type="password" autoComplete="new-password" minLength={8} maxLength={128} required value={newPassword} onChange={(event) => setNewPassword(event.target.value)} className="w-full rounded-lg border border-slate-300 px-3 py-2.5 text-sm outline-none focus:border-orange-400 focus:ring-4 focus:ring-orange-100" /></div>
                          <div><label htmlFor="confirm-password" className="mb-2 block text-sm font-medium text-slate-700">{t('auth.confirmPassword')}</label><input id="confirm-password" type="password" autoComplete="new-password" minLength={8} maxLength={128} required value={confirmPassword} onChange={(event) => setConfirmPassword(event.target.value)} className="w-full rounded-lg border border-slate-300 px-3 py-2.5 text-sm outline-none focus:border-orange-400 focus:ring-4 focus:ring-orange-100" /></div>
                          <div className="flex flex-col justify-end gap-3">
                            {passwordFeedback && <p className="text-sm text-rose-700" role="alert">{t(passwordFeedback)}</p>}
                            <button type="submit" disabled={passwordSubmitting || !currentPassword || !newPassword || !confirmPassword} className="rounded-lg bg-slate-900 px-4 py-2.5 text-sm font-semibold text-white transition hover:bg-orange-600 disabled:cursor-not-allowed disabled:bg-slate-300">{passwordSubmitting ? t('auth.changingPassword') : t('auth.updatePassword')}</button>
                          </div>
                        </form>
                      </div>
                    </div>
                  )}

                  {currentPath === '/pos' && user.permissions.includes('sales.read') && !user.password_reset_required && <SalesTerminal accessToken={accessToken} userId={user.id} canCreate={user.permissions.includes('sales.create')} canRefund={user.permissions.includes('sales.refund')} />}
                  {currentPath === '/customer-display' && <CustomerDisplay />}
                  {currentPath === '/settings/business' && user.permissions.includes('business.read') && !user.password_reset_required && <BusinessSetup accessToken={accessToken} canUpdate={user.permissions.includes('business.update')} />}
                  {currentPath === '/settings/tax' && user.permissions.includes('tax.manage') && !user.password_reset_required && <TaxConfigurationPanel accessToken={accessToken} />}
                  {currentPath === '/settings/users' && user.permissions.includes('users.read') && !user.password_reset_required && <UserAdministration accessToken={accessToken} />}
                  {currentPath === '/settings/promotions' && user.permissions.includes('promotions.read') && !user.password_reset_required && <PromotionManagement accessToken={accessToken} />}
                  {currentPath === '/settings/catalogue' && user.permissions.includes('catalogue.read') && !user.password_reset_required && <CatalogueManagement accessToken={accessToken} canManage={user.permissions.includes('catalogue.manage')} />}
                  {currentPath === '/settings/inventory' && user.permissions.includes('inventory.read') && !user.password_reset_required && <InventoryManagement accessToken={accessToken} canManage={user.permissions.includes('inventory.manage')} />}

                  {!['/', '/dashboard', '/pos', '/settings/account', '/settings/business', '/settings/tax', '/settings/users', '/settings/promotions', '/settings/catalogue', '/settings/inventory'].includes(currentPath) && (
                    <div className="rounded-2xl border border-slate-200 bg-white p-6 text-sm text-slate-600">
                      {activeLanguage === 'th' ? 'ไม่พบหน้าที่ต้องการ หรือบัญชีนี้ไม่มีสิทธิ์เข้าถึง' : 'Page not found or your account does not have access.'}
                    </div>
                  )}
                </div>
              </div>
            </div>
          </section>
        )}
      </main>
    </div>
  )
}

export default App
