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
  updateDisplayName,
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
import { loadRecentSales, loadSalesReport, type SaleSummary, type SalesReportSummary } from './features/sales/api'
import { SaleReceiptDialog } from './features/sales/SaleReceiptDialog'
import { NetworkSettings } from './features/network/NetworkSettings'

type AuthStatus = 'checking' | 'anonymous' | 'authenticated'
const reportToday = new Date()
const formatLocalDate = (date: Date) => `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`
const defaultReportFrom = formatLocalDate(new Date(reportToday.getFullYear(), reportToday.getMonth(), 1))
const defaultReportTo = formatLocalDate(reportToday)

function BackOffice({ accessToken, canRefund }: { accessToken: string; canRefund: boolean }) {
  const { i18n } = useTranslation()
  const [from, setFrom] = useState(defaultReportFrom)
  const [to, setTo] = useState(defaultReportTo)
  const [sales, setSales] = useState<SaleSummary[]>([])
  const [report, setReport] = useState<SalesReportSummary | null>(null)
  const [selectedSaleId, setSelectedSaleId] = useState<string | null>(null)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState('')
  const th = i18n.language === 'th'

  const refresh = async () => {
    setLoading(true)
    setError('')
    try {
      const [rows, summary] = await Promise.all([
        loadRecentSales(accessToken, from, to),
        loadSalesReport(accessToken, from, to),
      ])
      setSales(rows)
      setReport(summary)
    } catch {
      setError(th ? 'โหลดรายงานบัญชีไม่สำเร็จ' : 'Unable to load accounting report')
    } finally {
      setLoading(false)
    }
  }
  useEffect(() => {
    let active = true
    void Promise.all([loadRecentSales(accessToken, from, to), loadSalesReport(accessToken, from, to)])
      .then(([rows, summary]) => { if (active) { setSales(rows); setReport(summary) } })
      .catch(() => { if (active) setError(th ? 'โหลดรายงานบัญชีไม่สำเร็จ' : 'Unable to load accounting report') })
      .finally(() => { if (active) setLoading(false) })
    return () => { active = false }
  }, [accessToken, from, to, th])

  const currency = (value: number | string) => new Intl.NumberFormat(th ? 'th-TH' : 'en-US', { style: 'currency', currency: 'THB' }).format(Number(value || 0))
  const exportCsv = () => {
    const headers = th
      ? ['เลขที่ใบเสร็จ','วันที่','ยอดก่อนส่วนลด','ส่วนลด','คืนเงิน','ยอดสุทธิหลังคืนเงิน','ภาษี','สถานะ']
      : ['Receipt','Date','Subtotal','Discount','Refund','Net total after refunds','Tax','Status']
    const rows = sales.map(sale => [sale.sale_no, new Date(sale.occurred_at).toISOString(), sale.subtotal, sale.discount_total, sale.refund_total, sale.status === 'void' ? '0' : (Number(sale.grand_total) - Number(sale.refund_total)).toFixed(2), sale.tax_total, sale.status])
    const csv = [headers, ...rows].map(row => row.map(value => `"${String(value ?? '').replace(/"/g, '""')}"`).join(',')).join('\r\n')
    const url = URL.createObjectURL(new Blob(['\ufeff', csv], { type: 'text/csv;charset=utf-8' }))
    const anchor = document.createElement('a')
    anchor.href = url
    anchor.download = `arttechpos-sales-${from}-to-${to}.csv`
    anchor.click()
    URL.revokeObjectURL(url)
  }

  const metric = (label: string, value: string, detail?: string, emphasis = false) => (
    <article className={`rounded-2xl border p-4 shadow-sm sm:p-5 ${emphasis ? 'border-emerald-200 bg-emerald-50' : 'border-slate-200 bg-white'}`}>
      <p className={`text-sm font-medium ${emphasis ? 'text-emerald-800' : 'text-slate-500'}`}>{label}</p>
      <p className={`mt-2 text-xl font-bold tabular-nums sm:text-2xl ${emphasis ? 'text-emerald-900' : 'text-slate-950'}`}>{value}</p>
      {detail && <p className={`mt-1 text-xs ${emphasis ? 'text-emerald-800' : 'text-slate-500'}`}>{detail}</p>}
    </article>
  )

  return <section className="space-y-5">
    <header><p className="text-xs font-semibold tracking-[0.16em] text-slate-400">ARTTECH POS · BACK OFFICE</p><h2 className="mt-1 text-2xl font-bold text-slate-950">{th ? 'บัญชีและรายงาน' : 'Accounts & reports'}</h2><p className="mt-1 text-sm text-slate-500">{th ? 'สรุปยอดขาย ต้นทุน กำไร และทะเบียนรายการขายตามช่วงวันที่' : 'Sales, cost, gross profit and transaction register by date range'}</p></header>
    <form onSubmit={event => { event.preventDefault(); void refresh() }} className="flex flex-wrap items-end gap-3 rounded-2xl border border-slate-200 bg-white p-4 shadow-sm">
      <label className="grid gap-1 text-xs font-semibold text-slate-500">{th ? 'ตั้งแต่วันที่' : 'From'}<input type="date" value={from} max={to || undefined} onChange={event => setFrom(event.target.value)} className="rounded-lg border border-slate-300 px-3 py-2 text-sm font-normal text-slate-800" /></label>
      <label className="grid gap-1 text-xs font-semibold text-slate-500">{th ? 'ถึงวันที่' : 'To'}<input type="date" value={to} min={from || undefined} onChange={event => setTo(event.target.value)} className="rounded-lg border border-slate-300 px-3 py-2 text-sm font-normal text-slate-800" /></label>
      <button type="submit" disabled={loading || !from || !to || from > to} className="rounded-lg bg-slate-900 px-4 py-2.5 text-sm font-semibold text-white hover:bg-orange-600 disabled:opacity-50">{loading ? (th ? 'กำลังโหลด...' : 'Loading...') : (th ? 'แสดงรายงาน' : 'Show report')}</button>
      <button type="button" onClick={exportCsv} disabled={loading || !sales.length} className="rounded-lg border border-slate-300 bg-white px-4 py-2.5 text-sm font-semibold text-slate-700 hover:bg-slate-50 disabled:opacity-50">{th ? 'ส่งออก CSV' : 'Export CSV'}</button>
    </form>
    {error && <p role="alert" className="rounded-lg bg-rose-50 p-3 text-sm text-rose-700">{error}</p>}
    {report && <>
      <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
        {metric(th ? 'ยอดขายสุทธิหลังคืนเงิน' : 'Net sales after refunds', currency(report.net_sales))}
        {metric(th ? 'จำนวนบิล' : 'Receipts', report.sales_count.toLocaleString(th ? 'th-TH' : 'en-US'), th ? 'ไม่รวมบิลที่ยกเลิก' : 'Excludes voided sales')}
        {metric(th ? 'ส่วนลดรวม' : 'Total discounts', currency(report.discount_total))}
        {metric(th ? 'ยอดคืนเงิน' : 'Refunds', currency(report.refund_total))}
        {metric(th ? 'ต้นทุนขาย' : 'Cost of goods sold', currency(report.cost_total), `${report.costed_line_count}/${report.sale_line_count} ${th ? 'รายการมีข้อมูลต้นทุน' : 'lines have cost snapshots'} (${report.cost_coverage_percent}%)`)}
        {metric(th ? 'กำไรขั้นต้น' : 'Gross profit', report.gross_profit === null ? (th ? 'ข้อมูลต้นทุนไม่ครบ' : 'Incomplete cost data') : currency(report.gross_profit), report.gross_profit === null ? (th ? 'ไม่แสดงกำไรเพื่อป้องกันตัวเลขคลาดเคลื่อน' : 'Withheld to avoid misleading figures') : (th ? 'ยอดขายสุทธิ − ต้นทุนขายสุทธิ' : 'Net sales − net cost'), report.gross_profit !== null)}
      </div>
      <div className="grid gap-3 sm:grid-cols-2">
        {metric(th ? 'ยอดก่อนส่วนลด' : 'Subtotal before discounts', currency(report.subtotal_total))}
        {metric(th ? 'ภาษีขายที่บันทึก' : 'Recorded sales tax', currency(report.tax_total), th ? 'กิจการยังไม่ได้จดทะเบียน VAT' : 'Business is not VAT registered')}
      </div>
      {Number(report.cost_coverage_percent) < 100 && <p className="rounded-xl border border-amber-200 bg-amber-50 p-4 text-sm leading-6 text-amber-900">{th ? `ข้อมูลต้นทุนครอบคลุม ${report.cost_coverage_percent}% ของรายการขายเท่านั้น บิลเก่าที่ไม่มีต้นทุน ณ วันที่ขายจะไม่ถูกนำไปคำนวณกำไร` : `Cost data covers only ${report.cost_coverage_percent}% of sale lines. Historical lines without a cost snapshot are excluded from gross-profit calculation.`}</p>}
    </>}
    <section className="overflow-hidden rounded-2xl border border-slate-200 bg-white shadow-sm">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-100 px-5 py-4"><div><h3 className="font-bold text-slate-900">{th ? 'ทะเบียนรายการขาย' : 'Sales register'}</h3><p className="mt-1 text-xs text-slate-500">{th ? 'เลือกบิลเพื่อดูรายละเอียดและดำเนินการคืนเงินตามสิทธิ์' : 'Select a receipt to view details and perform authorized refunds'}</p></div><span className="rounded-full bg-slate-100 px-3 py-1 text-xs text-slate-600">{sales.length} {th ? 'รายการ' : 'records'}</span></div>
      {loading ? <p className="p-6 text-sm text-slate-500">{th ? 'กำลังโหลด...' : 'Loading...'}</p> : <div className="max-h-[65vh] overflow-auto"><table className="w-full min-w-[760px] text-left text-sm"><thead className="sticky top-0 bg-slate-50 text-xs text-slate-500"><tr><th className="px-5 py-3">{th ? 'เลขที่ใบเสร็จ' : 'Receipt'}</th><th className="px-5 py-3">{th ? 'วันที่' : 'Date'}</th><th className="px-5 py-3 text-right">{th ? 'ยอดก่อนส่วนลด' : 'Subtotal'}</th><th className="px-5 py-3 text-right">{th ? 'ส่วนลด' : 'Discount'}</th><th className="px-5 py-3 text-right">{th ? 'คืนเงิน' : 'Refund'}</th><th className="px-5 py-3 text-right">{th ? 'ยอดสุทธิหลังคืนเงิน' : 'Net after refunds'}</th><th className="px-5 py-3">{th ? 'สถานะ' : 'Status'}</th></tr></thead><tbody className="divide-y divide-slate-100">{sales.map(sale => <tr key={sale.id}><td className="px-5 py-3 font-semibold"><button type="button" onClick={() => setSelectedSaleId(sale.id)} className="text-slate-800 underline decoration-slate-300 underline-offset-2 hover:decoration-slate-900">{sale.sale_no}</button></td><td className="whitespace-nowrap px-5 py-3 text-slate-500">{new Date(sale.occurred_at).toLocaleString(th ? 'th-TH' : 'en-US')}</td><td className="px-5 py-3 text-right tabular-nums">{currency(sale.subtotal)}</td><td className="px-5 py-3 text-right tabular-nums">{currency(sale.discount_total)}</td><td className="px-5 py-3 text-right tabular-nums">{currency(sale.refund_total)}</td><td className="px-5 py-3 text-right font-semibold tabular-nums">{currency(sale.status === 'void' ? 0 : Number(sale.grand_total) - Number(sale.refund_total))}</td><td className="px-5 py-3 text-slate-600">{sale.status}</td></tr>)}{!sales.length && <tr><td colSpan={7} className="px-5 py-8 text-center text-slate-500">{th ? 'ไม่พบรายการขายในช่วงวันที่นี้' : 'No sales found in this date range'}</td></tr>}</tbody></table></div>}
    </section>
    <p className="rounded-xl border border-slate-200 bg-slate-50 p-4 text-xs leading-6 text-slate-600">{th ? 'รายงานนี้เป็นทะเบียนภายในเพื่อช่วยตรวจสอบข้อมูล ไม่ใช่แบบยื่นภาษีหรือคำรับรองว่าปฏิบัติตามข้อกำหนดสรรพากรครบถ้วน กำไรขั้นต้นจะแสดงเมื่อข้อมูลต้นทุนครบทุกบรรทัดเท่านั้น โปรดเก็บเอกสารซื้อสินค้า ค่าใช้จ่าย และเอกสารประกอบอื่นไว้ด้วย' : 'This is an internal register, not a tax filing or a certification of tax compliance. Gross profit is shown only when every sale line has a cost snapshot. Keep supplier invoices, expense records and supporting documents separately.'}</p>
    {selectedSaleId && <SaleReceiptDialog accessToken={accessToken} saleId={selectedSaleId} canRefund={canRefund} onClose={() => setSelectedSaleId(null)} onChanged={refresh} />}
  </section>
}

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
  const [displayName, setDisplayName] = useState('')
  const [displayNameSubmitting, setDisplayNameSubmitting] = useState(false)
  const [displayNameFeedback, setDisplayNameFeedback] = useState('')
  const [currentPath, setCurrentPath] = useState(() => window.location.pathname)

  const updatePath = (path: string, pushHistory = true) => {
    const update = () => {
      if (pushHistory && window.location.pathname !== path) window.history.pushState({}, '', path)
      setCurrentPath(path)
    }
    const transitionDocument = document as Document & {
      startViewTransition?: (callback: () => void) => unknown
    }
    const reduceMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches

    if (transitionDocument.startViewTransition && !reduceMotion) {
      transitionDocument.startViewTransition(update)
    } else {
      update()
    }
  }

  const navigate = (path: string) => updatePath(path)

  useEffect(() => {
    const syncPath = () => updatePath(window.location.pathname, false)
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

  useEffect(() => {
    setDisplayName(user?.display_name ?? '')
    setDisplayNameFeedback('')
  }, [user?.id, user?.display_name])

  const handleDisplayNameChange = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault()
    if (!accessToken || !displayName.trim()) return
    setDisplayNameSubmitting(true)
    setDisplayNameFeedback('')
    try {
      const updatedUser = await updateDisplayName(accessToken, displayName.trim())
      setUser(updatedUser)
      setDisplayNameFeedback('auth.displayNameUpdated')
    } catch (error) {
      setDisplayNameFeedback(error instanceof AuthApiError && error.status === 400
        ? 'auth.displayNameInvalid'
        : 'auth.displayNameUpdateFailed')
    } finally {
      setDisplayNameSubmitting(false)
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
    <div className="flex h-dvh flex-col overflow-hidden bg-[#f4f6f8] text-slate-900">
      <header className="z-30 h-14 shrink-0 border-b border-slate-200 bg-white shadow-sm">
        <div className="mx-auto flex h-full w-full max-w-none items-center justify-between px-4 sm:px-6">
          <a href="/dashboard" onClick={(event) => { event.preventDefault(); navigate('/dashboard') }} className="text-lg font-extrabold tracking-[0.16em] text-orange-600">
            ARTTECH<span className="ml-1 font-medium tracking-normal text-slate-400">POS</span>
          </a>
          <div className="flex items-center gap-2">
            {user && <button type="button" onClick={() => void handleLogout()} disabled={isSubmitting} className="rounded-lg border border-slate-300 bg-white px-3 py-2 text-xs font-semibold text-slate-700 transition hover:border-rose-300 hover:bg-rose-50 hover:text-rose-700 disabled:opacity-50">{t('auth.signOut')}</button>}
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

      <main id="home" className="flex min-h-0 w-full flex-1 overflow-hidden px-3 py-2">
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
          <section className="h-full min-h-0 w-full overflow-hidden">
            <div className="mx-auto flex h-full min-h-0 w-full max-w-none flex-col px-1 py-1">
              <div className="grid h-full min-h-0 flex-1 items-stretch gap-3 lg:grid-cols-[190px_minmax(0,1fr)]">
                <aside className="h-full min-h-0 overflow-y-auto rounded-2xl border border-slate-200 bg-white p-2 shadow-sm">
                  <nav aria-label={activeLanguage === 'th' ? 'เมนูหลัก' : 'Main navigation'} className="flex gap-1 overflow-x-auto lg:flex-col lg:overflow-visible">
                    <p className="hidden px-3 pb-2 pt-1 text-[11px] font-semibold uppercase tracking-wider text-slate-400 lg:block">
                      {activeLanguage === 'th' ? 'พื้นที่ทำงาน' : 'Workspace'}
                    </p>
                    <a href="/dashboard" onClick={(event) => { event.preventDefault(); navigate('/dashboard') }}
                      aria-current={currentPath === '/' || currentPath === '/dashboard' ? 'page' : undefined}
                      className={`shrink-0 rounded-lg px-3 py-2.5 text-sm font-medium transition ${currentPath === '/' || currentPath === '/dashboard' ? 'bg-orange-500 text-white' : 'text-slate-600 hover:bg-slate-100'}`}>
                      {activeLanguage === 'th' ? 'ภาพรวม' : 'Overview'}
                    </a>
                    {user.roles.includes('manager') && user.permissions.includes('sales.read') && (
                      <>
                      <a href="/back-office" onClick={(event) => { event.preventDefault(); navigate('/back-office') }} aria-current={currentPath === '/back-office' ? 'page' : undefined} className={`shrink-0 rounded-lg px-3 py-2.5 text-sm font-medium transition ${currentPath === '/back-office' ? 'bg-orange-500 text-white' : 'text-slate-600 hover:bg-slate-100'}`}>
                        {activeLanguage === 'th' ? 'บัญชีและรายงาน' : 'Accounts & reports'}
                      </a>
                      <a href="/pos" onClick={(event) => { event.preventDefault(); navigate('/pos') }}
                        aria-current={currentPath === '/pos' ? 'page' : undefined}
                        className={`shrink-0 rounded-lg px-3 py-2.5 text-sm font-medium transition ${currentPath === '/pos' ? 'bg-orange-500 text-white' : 'text-slate-600 hover:bg-slate-100'}`}>
                        {activeLanguage === 'th' ? 'ขายหน้าร้าน' : 'Point of sale'}
                      </a>
                      </>
                    )}
                    <p className="hidden px-3 pb-1 pt-4 text-[11px] font-semibold uppercase tracking-wider text-slate-400 lg:block">
                      {activeLanguage === 'th' ? 'การตั้งค่า' : 'Settings'}
                    </p>
                    <div className="hidden h-px bg-slate-100 lg:block" />
                    {user.roles.includes('manager') && (
                      <a href="/settings/network" onClick={(event) => { event.preventDefault(); navigate('/settings/network') }}
                        aria-current={currentPath === '/settings/network' ? 'page' : undefined}
                        className={`shrink-0 rounded-lg px-3 py-2.5 text-sm font-medium transition ${currentPath === '/settings/network' ? 'bg-orange-500 text-white' : 'text-slate-600 hover:bg-slate-100'}`}>
                        {activeLanguage === 'th' ? 'เครือข่าย (Network)' : 'Network'}
                      </a>
                    )}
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

                <div className={currentPath === '/pos' ? "min-h-0 min-w-0 overflow-hidden" : "min-h-0 min-w-0 overflow-y-auto"}>
                  {currentPath !== '/pos' && (
                    <div className="mb-4 flex flex-wrap items-center justify-between gap-4">
                      <div>
                        <p className="text-xs font-semibold tracking-[0.18em] text-slate-400">ARTTECH POS</p>
                        <h1 className="mt-1 text-2xl font-semibold tracking-tight text-slate-950">
                          {currentPath.startsWith('/settings/') ? (activeLanguage === 'th' ? 'ตั้งค่า' : 'Settings') : t('auth.dashboardWelcome', { name: user.display_name })}
                        </h1>
                        <p className="mt-1 text-sm text-slate-500">{t('auth.signedInAs', { username: user.username })}</p>
                      </div>
                    </div>
                  )}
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
                        <form className="mt-4 grid gap-4 sm:grid-cols-2" onSubmit={handleDisplayNameChange}>
                          <div className="sm:col-span-2">
                            <label htmlFor="account-display-name" className="mb-2 block text-sm font-medium text-slate-700">{t('auth.displayName')}</label>
                            <input id="account-display-name" type="text" required minLength={1} maxLength={160} value={displayName} onChange={event => setDisplayName(event.target.value)} className="w-full max-w-xl rounded-lg border border-slate-300 px-3 py-2.5 text-sm outline-none focus:border-orange-400 focus:ring-4 focus:ring-orange-100" />
                            <p className="mt-1 text-xs text-slate-500">{t('auth.displayNameHint')}</p>
                          </div>
                          <div className="flex flex-col justify-end gap-2">
                            {displayNameFeedback && <p className={`text-sm ${displayNameFeedback === 'auth.displayNameUpdated' ? 'text-emerald-700' : 'text-rose-700'}`} role="status">{t(displayNameFeedback)}</p>}
                            <button type="submit" disabled={displayNameSubmitting || !displayName.trim() || displayName.trim() === user.display_name} className="w-fit rounded-lg bg-slate-900 px-4 py-2.5 text-sm font-semibold text-white transition hover:bg-orange-600 disabled:cursor-not-allowed disabled:bg-slate-300">{displayNameSubmitting ? t('auth.savingDisplayName') : t('auth.saveDisplayName')}</button>
                          </div>
                        </form>
                        <dl className="mt-5 grid gap-4 border-t border-slate-100 pt-4 sm:grid-cols-2">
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

                  {currentPath === '/back-office' && user.roles.includes('manager') && user.permissions.includes('sales.read') && !user.password_reset_required && <BackOffice accessToken={accessToken} canRefund={user.permissions.includes('sales.refund')} />}
                  {currentPath === '/pos' && user.permissions.includes('sales.read') && !user.password_reset_required && <SalesTerminal accessToken={accessToken} userId={user.id} canCreate={user.permissions.includes('sales.create')} />}
                  {currentPath === '/customer-display' && <CustomerDisplay />}
                  {currentPath === '/settings/business' && user.permissions.includes('business.read') && !user.password_reset_required && <BusinessSetup accessToken={accessToken} canUpdate={user.permissions.includes('business.update')} />}
                  {currentPath === '/settings/network' && user.roles.includes('manager') && !user.password_reset_required && <NetworkSettings accessToken={accessToken} canDeploy={user.roles.includes('manager')} />}
                  {currentPath === '/settings/tax' && user.permissions.includes('tax.manage') && !user.password_reset_required && <TaxConfigurationPanel accessToken={accessToken} />}
                  {currentPath === '/settings/users' && user.permissions.includes('users.read') && !user.password_reset_required && <UserAdministration accessToken={accessToken} />}
                  {currentPath === '/settings/promotions' && user.permissions.includes('promotions.read') && !user.password_reset_required && <PromotionManagement accessToken={accessToken} />}
                  {currentPath === '/settings/catalogue' && user.permissions.includes('catalogue.read') && !user.password_reset_required && <CatalogueManagement accessToken={accessToken} canManage={user.permissions.includes('catalogue.manage')} />}
                  {currentPath === '/settings/inventory' && user.permissions.includes('inventory.read') && !user.password_reset_required && <InventoryManagement accessToken={accessToken} canManage={user.permissions.includes('inventory.manage')} />}

                  {((currentPath === '/back-office' && !user.roles.includes('manager')) || !['/', '/dashboard', '/pos', '/back-office', '/settings/account', '/settings/business', '/settings/network', '/settings/tax', '/settings/users', '/settings/promotions', '/settings/catalogue', '/settings/inventory'].includes(currentPath)) && (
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
