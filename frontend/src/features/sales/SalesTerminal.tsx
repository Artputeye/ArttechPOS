import { useEffect, useMemo, useRef, useState, type FormEvent } from 'react'
import { useTranslation } from 'react-i18next'
import QRCode from 'qrcode'
import { AuthApiError } from '../../auth/api'
import { checkout, loadSellableProducts, loadDiscountPromotions, loadPromptPaySettings, type PromptPaySettings, type SellableProduct } from './api'
import { buildPromptPayPayload } from './promptpay'
import type { Promotion } from '../promotions/api'
import { loadCachedCatalogue } from '../../offline/db'
import { createLocalCustomerDisplayTransport, type CustomerDisplayPaymentQr } from './customerDisplayTransport'

type CartLine = { product: SellableProduct; quantity: string }
type PaymentLine = { method: string; amount: string; amount_received: string }
type PromptPayDialogState = { dataUrl: string; amount: string; payments: PaymentLine[]; settings: PromptPaySettings }
type Props = { accessToken: string; userId: string; canCreate: boolean }
const methods = ['cash', 'promptpay_qr', 'credit_debit_card']
const money = (value: number) => value.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 })

export function SalesTerminal({ accessToken, userId, canCreate }: Props) {
  const { t, i18n } = useTranslation()
  const [products, setProducts] = useState<SellableProduct[]>([])
    const [promptPayDialog, setPromptPayDialog] = useState<PromptPayDialogState | null>(null)
  const [customerPaymentQr, setCustomerPaymentQr] = useState<CustomerDisplayPaymentQr | null>(null)
  const [promptPayVerified, setPromptPayVerified] = useState(false)
  const [discountPromotions, setDiscountPromotions] = useState<Promotion[]>([])
  const [cart, setCart] = useState<CartLine[]>([])
  const [payments, setPayments] = useState<PaymentLine[]>([{ method: 'cash', amount: '0.00', amount_received: '' }])
  const [search, setSearch] = useState('')
  const [loading, setLoading] = useState(true)
  const [isOnline, setIsOnline] = useState(() => navigator.onLine)
  const [catalogueExpiresAt, setCatalogueExpiresAt] = useState<number | null>(null)
  const [currentTime, setCurrentTime] = useState(() => Date.now())
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [feedback, setFeedback] = useState('')
    const pendingCheckout = useRef<{ fingerprint: string; key: string } | null>(null)
  const subtotal = useMemo(() => cart.reduce((sum, line) => sum + Number(line.quantity || 0) * Number(line.product.unit_price), 0), [cart])
  const promotionLines = (promotion: Promotion) => cart.filter(line => !promotion.product_id || line.product.product_id === promotion.product_id)
  const promotionSubtotal = (promotion: Promotion) => promotionLines(promotion).reduce((sum, line) => sum + Number(line.quantity || 0) * Number(line.product.unit_price), 0)
  const promotionBaseQuantity = (promotion: Promotion) => promotionLines(promotion).reduce((sum, line) => sum + Number(line.quantity || 0) * Number(line.product.conversion_factor), 0)
  const appliedPromotion = discountPromotions.find(item => {
    const eligibleSubtotal = promotionSubtotal(item)
    if (eligibleSubtotal < Number(item.minimum_subtotal) || eligibleSubtotal <= 0) return false
    if (item.promotion_type === 'bogo') {
      const bundleSize = Number(item.buy_quantity) + Number(item.get_quantity)
      return bundleSize > 0 && Math.floor(promotionBaseQuantity(item) / bundleSize) > 0
    }
    return true
  })
  const eligibleSubtotal = appliedPromotion ? promotionSubtotal(appliedPromotion) : 0
  const eligibleBaseQuantity = appliedPromotion ? promotionBaseQuantity(appliedPromotion) : 0
  const freeBaseQuantity = appliedPromotion?.promotion_type === 'bogo'
    ? Math.floor(eligibleBaseQuantity / (Number(appliedPromotion.buy_quantity) + Number(appliedPromotion.get_quantity))) * Number(appliedPromotion.get_quantity)
    : 0
  const discountTotal = appliedPromotion
    ? appliedPromotion.promotion_type === 'percent'
      ? Math.min(eligibleSubtotal, Math.round((eligibleSubtotal * Number(appliedPromotion.discount_value) + Number.EPSILON) * 100) / 100)
      : appliedPromotion.promotion_type === 'fixed'
        ? Math.min(eligibleSubtotal, Number(appliedPromotion.discount_value))
        : Math.min(eligibleSubtotal, eligibleBaseQuantity > 0 ? Math.round((eligibleSubtotal * freeBaseQuantity / eligibleBaseQuantity + Number.EPSILON) * 100) / 100 : 0)
    : 0
  const total = Math.max(0, subtotal - discountTotal)

  useEffect(() => {
    const transport = createLocalCustomerDisplayTransport()
    const publish = () => transport.publish({
      currency: 'THB',
      total,
      discountTotal,
      paymentQr: customerPaymentQr,
      cashReceived: payments.some(payment => payment.method === 'cash')
        ? payments.length === 1
          ? Number(payments[0].amount_received || total)
          : payments.filter(payment => payment.method === 'cash').reduce((sum, payment) => sum + Number(payment.amount_received || payment.amount || 0), 0)
        : null,
      changeDue: payments.some(payment => payment.method === 'cash')
        ? payments.length === 1
          ? Math.max(0, Number(payments[0].amount_received || total) - total)
          : payments.filter(payment => payment.method === 'cash').reduce((sum, payment) => sum + Math.max(0, Number(payment.amount_received || payment.amount || 0) - Number(payment.amount || 0)), 0)
        : null,
      lines: cart.map(line => ({
        name: line.product.product_name,
        unit: line.product.unit_name,
        quantity: line.quantity,
        unitPrice: Number(line.product.unit_price),
        lineTotal: Number(line.quantity || 0) * Number(line.product.unit_price),
      })),
    })
    const unsubscribe = transport.onSnapshotRequest(publish)
    publish()
    return () => {
      unsubscribe()
      transport.close()
    }
  }, [cart, total, discountTotal, customerPaymentQr, payments])

  const openCustomerDisplay = () => {
    window.open('/customer-display', '_blank', 'noopener,noreferrer')
  }

  useEffect(() => {
    const timer = window.setInterval(() => setCurrentTime(Date.now()), 30_000)
    return () => window.clearInterval(timer)
  }, [])

  const refresh = async () => {
    const items = await loadSellableProducts(accessToken, search.trim())
    setProducts(items)
  }
  useEffect(() => {
    let active = true
    void loadDiscountPromotions().then(items => { if (active) setDiscountPromotions(items) }).catch(() => { if (active) setDiscountPromotions([]) })
    return () => { active = false }
  }, [])
  useEffect(() => {
    let active = true
    const timer = window.setTimeout(() => {
      void (async () => {
        try {
          const items = await loadSellableProducts(accessToken, search.trim())
          if (!active) return
          setProducts(items)
        } catch {
          const cached = await loadCachedCatalogue<SellableProduct>(userId)
          if (active && cached) {
            setProducts(cached.products)
            setCatalogueExpiresAt(cached.expiresAt)
            setCurrentTime(Date.now())
          } else if (active) {
            setError('sales.loadFailed')
          }
        } finally {
          if (active) setLoading(false)
        }
      })()
    }, 180)
    return () => { active = false; window.clearTimeout(timer) }
  }, [accessToken, search, userId])

  useEffect(() => {
    const updateOnline = () => setIsOnline(navigator.onLine)
    window.addEventListener('online', updateOnline)
    window.addEventListener('offline', updateOnline)
    return () => {
      window.removeEventListener('online', updateOnline)
      window.removeEventListener('offline', updateOnline)
    }
  }, [])
  const effectivePayments = payments.length === 1
    ? [{ ...payments[0], amount: total.toFixed(2), amount_received: payments[0].method === "cash" && !payments[0].amount_received ? total.toFixed(2) : payments[0].amount_received }]
    : payments

  const term = search.trim().toLocaleLowerCase()
  const visible = products.filter(p => !term || [p.sku, p.product_name, p.barcode ?? '', p.unit_code, p.unit_name].some(v => v.toLocaleLowerCase().includes(term))).slice(0, 60)
  const add = (product: SellableProduct) => {
    setCart(current => {
      const found = current.find(line => line.product.product_unit_id === product.product_unit_id)
      return found
        ? current.map(line => line.product.product_unit_id === product.product_unit_id ? { ...line, quantity: String(Number(line.quantity) + 1) } : line)
        : [...current, { product, quantity: '1' }]
    })
    setError('')
    setFeedback('')
  }
  const changePayment = (index: number, patch: Partial<PaymentLine>) => setPayments(current => current.map((p, i) => i === index ? { ...p, ...patch } : p))
  const completeCheckout = async (validPayments: PaymentLine[]): Promise<boolean> => {
    setBusy(true)
    try {
      const lines = cart.map(line => ({ product_unit_id: line.product.product_unit_id, quantity: line.quantity }))
      const tenders = validPayments.map(p => ({ method: p.method, amount: p.amount, ...(p.method === 'cash' ? { amount_received: p.amount_received } : {}) }))
      const fingerprint = JSON.stringify({ lines, payments: tenders })
      const key = pendingCheckout.current?.fingerprint === fingerprint ? pendingCheckout.current.key : crypto.randomUUID()
      pendingCheckout.current = { fingerprint, key }
      const result = await checkout(accessToken, {
        idempotency_key: key,
        lines,
        payments: tenders,
      })
      pendingCheckout.current = null
      setCart([])
      setCustomerPaymentQr(null)
      setPayments([{ method: 'cash', amount: '0.00', amount_received: '' }])
      setFeedback(t('sales.salePosted', { number: result.sale.sale_no }))
      await refresh()
      return true
    } catch (caught) {
      if (caught instanceof AuthApiError && caught.status === 409) {
        switch (caught.message) {
          case 'insufficient_stock':
            setError('sales.insufficientStock')
            break
          case 'branch_setup_required':
            setError('sales.branchRequired')
            break
          case 'tax_configuration_required':
          case 'vat_configuration_required':
            setError('sales.taxConfigurationRequired')
            break
          case 'idempotency_key_reused':
            setError('sales.checkoutConflict')
            break
          default:
            setError('sales.checkoutFailed')
        }
      } else setError('sales.checkoutFailed')
      return false
    } finally { setBusy(false) }
  }
  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault()
    setError('')
    setFeedback('')
    if (!canCreate || !cart.length || !isOnline) return
    const validPayments = effectivePayments.filter(p => Number(p.amount) > 0)
    const paid = validPayments.reduce((sum, p) => sum + Number(p.amount), 0)
    if (Math.abs(paid - total) > 0.001) { setError('sales.paymentMismatch'); return }
    if (validPayments.some(p => p.method === 'cash' && Number(p.amount_received) < Number(p.amount))) { setError('sales.cashReceivedInvalid'); return }

    const promptPayLines = validPayments.filter(payment => payment.method === 'promptpay_qr')
    if (promptPayLines.length > 1) { setError('sales.promptpayMultipleLines'); return }
    if (promptPayLines.length === 1) {
      setBusy(true)
      try {
        const settings = await loadPromptPaySettings(accessToken)
        if (!settings.promptpay_phone) { setError('sales.promptpayNotConfigured'); return }
        const amount = promptPayLines[0].amount
        const payload = buildPromptPayPayload(settings.promptpay_phone, amount)
        const dataUrl = await QRCode.toDataURL(payload, { errorCorrectionLevel: 'M', margin: 2, width: 320 })
        setPromptPayVerified(false)
        setCustomerPaymentQr({ dataUrl, amount, recipientName: settings.recipient_name, phone: settings.promptpay_phone })
        setPromptPayDialog({ dataUrl, amount, payments: validPayments, settings })
      } catch {
        setError('sales.promptpayQrFailed')
      } finally {
        setBusy(false)
      }
      return
    }
    await completeCheckout(validPayments)
  }

  if (loading) return <section className="rounded-2xl border border-slate-200 bg-white p-6 text-sm text-slate-500">{t('sales.loading')}</section>
  return (
    <>
    <section className="flex h-full min-h-0 flex-col overflow-hidden rounded-2xl border border-slate-200 bg-white p-3 shadow-sm sm:p-4">
      {error && <p role="alert" className="rounded-lg border border-rose-200 bg-rose-50 px-3 py-2 text-sm text-rose-700">{t(error, { defaultValue: error })}</p>}
      {feedback && <p role="status" className="rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-sm text-emerald-700">{feedback}</p>}
      {!isOnline && <p role="status" className="rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-sm text-amber-800">{catalogueExpiresAt && currentTime < catalogueExpiresAt ? t('sales.offlineCatalogueReady', { expiresAt: new Date(catalogueExpiresAt).toLocaleString(i18n.language === 'th' ? 'th-TH' : 'en-US') }) : t('sales.offlineCatalogueExpired')}</p>}
      <div className="grid min-h-0 flex-1 gap-2 overflow-hidden lg:grid-cols-[minmax(0,1.15fr)_minmax(360px,0.85fr)]">
        <div className="flex min-h-0 flex-col gap-2 overflow-hidden">
          <header className="shrink-0 border-b border-slate-100 pb-2">
            <p className="text-xs font-semibold tracking-[0.16em] text-slate-400">{t('sales.eyebrow')}</p>
            <div className="flex flex-wrap items-center justify-between gap-2"><h2 className="text-xl font-semibold text-slate-950">{t('sales.title')}</h2><div className="flex items-center gap-2"><span className="rounded-full bg-slate-100 px-2.5 py-1 text-[11px] font-medium text-slate-500">{t('sales.currencyNote')}</span><button type="button" onClick={openCustomerDisplay} className="rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-[11px] font-semibold text-slate-600 transition hover:bg-slate-50">{t('customerDisplay.open')}</button></div></div>
            <p className="mt-1 text-sm text-slate-500">{t('sales.description')}</p>
            <label className="mt-2 block"><span className="mb-1 block text-sm font-medium text-slate-700">{t('sales.searchProducts')}</span><input value={search} onChange={e => setSearch(e.target.value)} placeholder={t('sales.searchPlaceholder')} className="w-full rounded-lg border border-slate-300 px-3 py-2.5 text-sm outline-none focus:border-slate-500 focus:ring-2 focus:ring-slate-100" /></label>
          </header>
          <div className="min-h-0 flex-1 grid grid-cols-1 gap-2 overflow-y-auto sm:grid-cols-2">
            {visible.map(product => <button key={product.product_unit_id} type="button" onClick={() => add(product)} disabled={!canCreate} className="rounded-lg border border-slate-200 p-3 text-left transition hover:border-slate-400 hover:bg-slate-50 disabled:cursor-not-allowed disabled:opacity-50">
              <span className="flex items-center gap-3">
                {product.image_url ? <img src={product.image_url} alt={product.product_name} className="h-12 w-12 shrink-0 rounded-lg object-cover" /> : <span className="flex h-12 w-12 shrink-0 items-center justify-center rounded-lg bg-slate-100 text-xs text-slate-400">IMG</span>}
                <span className="min-w-0"><span className="block truncate text-sm font-semibold text-slate-800">{product.product_name}</span><span className="mt-1 block truncate text-xs text-slate-500">{product.sku} · {product.unit_name} ({product.unit_code})</span></span>
              </span>
              <span className="mt-2 flex items-center justify-between gap-2"><span className="text-sm font-semibold text-slate-950">฿{money(Number(product.unit_price))}</span><span className="text-xs text-slate-500">{t('sales.stock')}: {product.quantity_on_hand} {product.base_unit_code}</span></span>
            </button>)}
            {!visible.length && <p className="col-span-full rounded-lg border border-dashed border-slate-200 p-6 text-center text-sm text-slate-500">{t('sales.noProducts')}</p>}
          </div>
        </div>
        <form onSubmit={submit} className="flex min-h-0 flex-col gap-2 overflow-hidden rounded-xl bg-slate-50 p-3">
<div className="shrink-0 border-b border-slate-200 pb-2">
            <div className="flex items-center justify-between text-xs text-slate-500"><span>{t('sales.cartSubtotal')}</span><span>฿{money(subtotal)}</span></div>
            {discountTotal > 0 && <div className="mt-1 flex items-center justify-between text-xs font-semibold text-emerald-700"><span>{appliedPromotion?.title}</span><span>−฿{money(discountTotal)}</span></div>}
            <div className="mt-1 flex items-center justify-between text-lg font-bold"><span>{t('sales.total')}</span><span>฿{money(total)}</span></div>
          </div>
          <div className="flex min-h-0 flex-1 flex-col overflow-hidden">
            <div className="mb-1 flex shrink-0 items-center justify-between"><h3 className="font-semibold text-slate-900">{t('sales.cart')}</h3><span className="text-xs text-slate-500">{t('sales.items', { count: cart.length })}</span></div>
            <div className="min-h-0 flex-1 space-y-1 overflow-y-auto overscroll-contain">
            {cart.map(line => <div key={line.product.product_unit_id} className="flex items-center gap-2 rounded-md border border-slate-200 bg-white px-2 py-1.5">
              <div className="min-w-0 flex-1"><p className="truncate text-xs font-medium">{line.product.product_name}</p><p className="truncate text-[11px] text-slate-500">{line.product.unit_name} · ฿{money(Number(line.product.unit_price))}</p></div>
              <input aria-label={t('sales.quantity')} type="number" min={line.product.unit_precision ? 10 ** -line.product.unit_precision : 1} step={line.product.unit_precision ? 10 ** -line.product.unit_precision : 1} value={line.quantity} onChange={e => setCart(c => c.map(x => x.product.product_unit_id === line.product.product_unit_id ? { ...x, quantity: e.target.value } : x))} className="w-16 shrink-0 rounded-md border border-slate-300 px-1.5 py-1 text-xs" />
              <span className="w-20 shrink-0 text-right text-xs font-semibold tabular-nums">฿{money(Number(line.quantity || 0) * Number(line.product.unit_price))}</span>
              <button type="button" aria-label={t('sales.remove')} onClick={() => setCart(c => c.filter(x => x.product.product_unit_id !== line.product.product_unit_id))} className="shrink-0 px-1 text-xs text-rose-600 hover:underline">×</button>
            </div>)}
            {!cart.length && <p className="rounded-lg border border-dashed border-slate-300 bg-white p-6 text-center text-sm text-slate-500">{t('sales.cartEmpty')}</p>}
            </div>
          </div>
          <section className="shrink-0 rounded-xl bg-slate-50 p-3">
            <div className="mb-2 flex items-center justify-between gap-2"><h4 className="text-sm font-semibold">{t('sales.payment')}</h4><button type="button" onClick={() => setPayments([...effectivePayments, { method: 'cash', amount: '', amount_received: '' }])} disabled={!cart.length || payments.length >= 5} className="text-xs font-medium text-slate-600 underline disabled:opacity-40">{t('sales.addPayment')}</button></div>
            <div className="flex min-h-[220px] flex-col content-start items-stretch gap-2">{effectivePayments.map((p, i) => <div key={i} className="min-w-0 space-y-2 rounded-lg border border-slate-200 bg-white p-3">
              <div className="grid grid-cols-3 gap-2">{methods.map(method => <button key={method} type="button" aria-pressed={p.method === method} onClick={() => changePayment(i, { method, amount_received: '' })} className={p.method === method ? 'flex min-h-20 min-w-0 flex-col items-center justify-center gap-1 rounded-md border border-orange-500 bg-orange-50 px-2 py-2 text-center font-semibold text-orange-700' : 'flex min-h-20 min-w-0 flex-col items-center justify-center gap-1 rounded-md border border-slate-200 bg-white px-2 py-2 text-center font-semibold text-slate-700 hover:border-orange-300'}><span aria-hidden="true" className="text-lg">{method === 'cash' ? '💵' : method === 'promptpay_qr' ? '▦' : '💳'}</span><span className="block w-full whitespace-normal break-words text-xs leading-tight">{t('sales.methods.' + method)}</span></button>)}</div>
              <div className="grid grid-cols-2 gap-2"><input aria-label={t('sales.paymentAmount')} type="number" min="0.01" step="0.01" value={p.amount} readOnly={effectivePayments.length === 1} onChange={e => changePayment(i, { amount: e.target.value })} placeholder={t('sales.paymentAmount')} className="min-w-0 w-full rounded-md border border-slate-300 px-3 py-2 text-sm" />
              {p.method === 'cash' && <><input aria-label={t('sales.cashReceived')} type="number" min="0.01" step="0.01" value={p.amount_received} onChange={e => changePayment(i, { amount_received: e.target.value })} placeholder={t('sales.cashReceived')} className="min-w-0 w-full rounded-md border border-slate-300 px-3 py-2 text-sm" /><div className="col-span-2 flex min-h-12 items-center justify-between rounded-md bg-emerald-50 px-3 py-2 text-sm"><span className="font-semibold text-emerald-800">{t('sales.changeDue')}</span><span className="text-base font-bold tabular-nums text-emerald-800">฿{money(Math.max(0, Number(p.amount_received || 0) - Number(p.amount || 0)))}</span></div></>}
              {payments.length > 1 && <button type="button" onClick={() => setPayments(current => current.filter((_, index) => index !== i))} className="col-span-2 min-h-8 text-left text-xs font-medium text-rose-600 hover:underline">{t('sales.removePayment')}</button>}</div>
            </div>)}</div>
          </section>
          <button type="submit" disabled={!canCreate || !cart.length || busy || !isOnline} className="w-full shrink-0 rounded-lg bg-slate-900 px-4 py-3 text-sm font-semibold text-white transition hover:bg-orange-600 disabled:cursor-not-allowed disabled:opacity-50">{busy ? t('sales.processing') : t('sales.completeSale')}</button>
          {!isOnline && <p className="text-xs text-amber-700">{t('sales.offlineCheckoutUnavailable')}</p>}
        </form>
      </div>
    </section>
    {promptPayDialog && <div role="dialog" aria-modal="true" aria-labelledby="promptpay-dialog-title" className="fixed inset-0 z-50 flex items-center justify-center overflow-y-auto bg-slate-950/60 p-4">
      <div className="w-full max-w-md rounded-2xl bg-white p-5 shadow-2xl sm:p-6">
        <div className="text-center">
          <h2 id="promptpay-dialog-title" className="text-lg font-bold text-slate-950">{t('sales.promptpayQrTitle')}</h2>
          <p className="mt-1 text-sm text-slate-500">{t('sales.promptpayRecipient')}: <span className="font-semibold text-slate-800">{promptPayDialog.settings.recipient_name || '—'}</span></p>
          <p className="text-sm text-slate-500">{t('sales.promptpayPhoneLabel')}: <span className="font-semibold text-slate-800">{promptPayDialog.settings.promptpay_phone}</span></p>
          <div className="mx-auto my-4 w-fit rounded-xl border border-slate-200 bg-white p-3">
            <img src={promptPayDialog.dataUrl} alt={t('sales.promptpayQrTitle')} className="h-64 w-64" />
          </div>
          <p className="text-sm text-slate-500">{t('sales.promptpayQrAmount')}</p>
          <p className="text-3xl font-bold tabular-nums text-slate-950">฿{money(Number(promptPayDialog.amount))}</p>
        </div>
        <p className="mt-4 rounded-lg bg-amber-50 p-3 text-xs leading-5 text-amber-900">{t('sales.promptpayVerifyNotice')}</p>
        <label className="mt-4 flex cursor-pointer items-start gap-2 text-sm text-slate-800">
          <input type="checkbox" checked={promptPayVerified} onChange={event => setPromptPayVerified(event.target.checked)} className="mt-0.5 h-4 w-4 rounded border-slate-300" />
          <span>{t('sales.promptpayConfirm')}</span>
        </label>
        <div className="mt-5 grid grid-cols-2 gap-2">
          <button type="button" onClick={() => { setPromptPayDialog(null); setPromptPayVerified(false); setCustomerPaymentQr(null) }} disabled={busy} className="rounded-lg border border-slate-300 px-3 py-2.5 text-sm font-semibold text-slate-700 disabled:opacity-50">{t('sales.promptpayCancel')}</button>
          <button type="button" onClick={async () => { const completed = await completeCheckout(promptPayDialog.payments); if (completed) { setPromptPayDialog(null); setPromptPayVerified(false); setCustomerPaymentQr(null) } }} disabled={!promptPayVerified || busy || !isOnline} className="rounded-lg bg-slate-900 px-3 py-2.5 text-sm font-semibold text-white hover:bg-orange-600 disabled:cursor-not-allowed disabled:opacity-40">{busy ? t('sales.processing') : t('sales.promptpayConfirm')}</button>
        </div>
      </div>
    </div>}
    </>
  )
}
