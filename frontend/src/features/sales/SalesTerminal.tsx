import { useEffect, useMemo, useRef, useState, type FormEvent } from 'react'
import { useTranslation } from 'react-i18next'
import { AuthApiError } from '../../auth/api'
import { checkout, loadRecentSales, loadSellableProducts, loadDiscountPromotions, type SaleSummary, type SellableProduct } from './api'
import type { Promotion } from '../promotions/api'
import { SaleReceiptDialog } from './SaleReceiptDialog'
import { loadCachedCatalogue } from '../../offline/db'
import { createLocalCustomerDisplayTransport } from './customerDisplayTransport'

type CartLine = { product: SellableProduct; quantity: string }
type PaymentLine = { method: string; amount: string; amount_received: string }
type Props = { accessToken: string; userId: string; canCreate: boolean; canRefund: boolean }
const methods = ['cash', 'bank_transfer', 'promptpay_qr', 'credit_debit_card', 'e_wallet']
const money = (value: number) => value.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 })

export function SalesTerminal({ accessToken, userId, canCreate, canRefund }: Props) {
  const { t, i18n } = useTranslation()
  const [products, setProducts] = useState<SellableProduct[]>([])
  const [recent, setRecent] = useState<SaleSummary[]>([])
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
  const [selectedSaleId, setSelectedSaleId] = useState<string | null>(null)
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
  }, [cart, total, discountTotal])

  const openCustomerDisplay = () => {
    window.open('/customer-display', '_blank', 'noopener,noreferrer')
  }

  useEffect(() => {
    const timer = window.setInterval(() => setCurrentTime(Date.now()), 30_000)
    return () => window.clearInterval(timer)
  }, [])

  const refresh = async () => {
    const [items, sales] = await Promise.all([loadSellableProducts(accessToken, search.trim()), loadRecentSales(accessToken)])
    setProducts(items)
    setRecent(sales)
  }
  useEffect(() => {
    let active = true
    void loadDiscountPromotions().then(items => { if (active) setDiscountPromotions(items) }).catch(() => { if (active) setDiscountPromotions([]) })
    return () => { active = false }
  }, [])
  useEffect(() => {
    let active = true
    void loadRecentSales(accessToken)
      .then(sales => { if (active) setRecent(sales) })
      .catch(() => { if (active) setError('sales.loadFailed') })
    return () => { active = false }
  }, [accessToken])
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
  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault()
    setError('')
    setFeedback('')
    if (!canCreate || !cart.length || !isOnline) return
    const validPayments = effectivePayments.filter(p => Number(p.amount) > 0)
    const paid = validPayments.reduce((sum, p) => sum + Number(p.amount), 0)
    if (Math.abs(paid - total) > 0.001) { setError('sales.paymentMismatch'); return }
    if (validPayments.some(p => p.method === 'cash' && Number(p.amount_received) < Number(p.amount))) { setError('sales.cashReceivedInvalid'); return }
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
      setPayments([{ method: 'cash', amount: '0.00', amount_received: '' }])
      setFeedback(t('sales.salePosted', { number: result.sale.sale_no }))
      await refresh()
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
    } finally { setBusy(false) }
  }

  if (loading) return <section className="rounded-2xl border border-slate-200 bg-white p-6 text-sm text-slate-500">{t('sales.loading')}</section>
  return (
    <>
    <section className="space-y-5 rounded-2xl border border-slate-200 bg-white p-5 shadow-sm sm:p-6">
      <header className="flex flex-wrap items-start justify-between gap-3">
        <div><p className="text-xs font-semibold tracking-[0.16em] text-slate-400">{t('sales.eyebrow')}</p><h2 className="mt-1 text-xl font-semibold text-slate-950">{t('sales.title')}</h2><p className="mt-1 text-sm text-slate-500">{t('sales.description')}</p></div>
        <div className="flex items-center gap-2"><span className="rounded-full bg-slate-100 px-3 py-1 text-xs font-medium text-slate-600">{t('sales.currencyNote')}</span><button type="button" onClick={openCustomerDisplay} className="rounded-lg border border-slate-300 bg-white px-3 py-2 text-xs font-semibold text-slate-700 transition hover:bg-slate-50">{t('customerDisplay.open')}</button></div>
      </header>
      {error && <p role="alert" className="rounded-lg border border-rose-200 bg-rose-50 px-3 py-2 text-sm text-rose-700">{t(error, { defaultValue: error })}</p>}
      {feedback && <p role="status" className="rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-sm text-emerald-700">{feedback}</p>}
      {!isOnline && <p role="status" className="rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-sm text-amber-800">{catalogueExpiresAt && currentTime < catalogueExpiresAt ? t('sales.offlineCatalogueReady', { expiresAt: new Date(catalogueExpiresAt).toLocaleString(i18n.language === 'th' ? 'th-TH' : 'en-US') }) : t('sales.offlineCatalogueExpired')}</p>}
      <div className="grid gap-5 xl:grid-cols-[1.15fr_0.85fr]">
        <div className="space-y-3">
          <label className="block"><span className="mb-1 block text-sm font-medium text-slate-700">{t('sales.searchProducts')}</span><input value={search} onChange={e => setSearch(e.target.value)} placeholder={t('sales.searchPlaceholder')} className="w-full rounded-lg border border-slate-300 px-3 py-2.5 text-sm outline-none focus:border-slate-500 focus:ring-2 focus:ring-slate-100" /></label>
          <div className="grid max-h-[430px] grid-cols-1 gap-2 overflow-y-auto sm:grid-cols-2">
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
        <form onSubmit={submit} className="space-y-4 rounded-xl bg-slate-50 p-4">
          <div className="flex items-center justify-between"><h3 className="font-semibold text-slate-900">{t('sales.cart')}</h3><span className="text-xs text-slate-500">{t('sales.items', { count: cart.length })}</span></div>
          <div className="max-h-64 space-y-2 overflow-y-auto">
            {cart.map(line => <div key={line.product.product_unit_id} className="rounded-lg border border-slate-200 bg-white p-3">
              <div className="flex items-start justify-between gap-2"><div className="min-w-0"><p className="truncate text-sm font-medium">{line.product.product_name}</p><p className="text-xs text-slate-500">{line.product.unit_name} · ฿{money(Number(line.product.unit_price))}</p></div><button type="button" onClick={() => setCart(c => c.filter(x => x.product.product_unit_id !== line.product.product_unit_id))} className="text-xs text-rose-600 hover:underline">{t('sales.remove')}</button></div>
              <div className="mt-2 flex items-center justify-between gap-3"><input aria-label={t('sales.quantity')} type="number" min={line.product.unit_precision ? 10 ** -line.product.unit_precision : 1} step={line.product.unit_precision ? 10 ** -line.product.unit_precision : 1} value={line.quantity} onChange={e => setCart(c => c.map(x => x.product.product_unit_id === line.product.product_unit_id ? { ...x, quantity: e.target.value } : x))} className="w-24 rounded-md border border-slate-300 px-2 py-1.5 text-sm" /><span className="text-sm font-semibold">฿{money(Number(line.quantity || 0) * Number(line.product.unit_price))}</span></div>
            </div>)}
            {!cart.length && <p className="rounded-lg border border-dashed border-slate-300 bg-white p-6 text-center text-sm text-slate-500">{t('sales.cartEmpty')}</p>}
          </div>
          <div className="border-t border-slate-200 pt-3">
            <div className="flex items-center justify-between text-sm text-slate-500"><span>{t('sales.cartSubtotal')}</span><span>฿{money(subtotal)}</span></div>
            {discountTotal > 0 && <div className="mt-1 flex items-center justify-between text-sm font-semibold text-emerald-700"><span>{appliedPromotion?.title}</span><span>−฿{money(discountTotal)}</span></div>}
            <div className="mt-2 flex items-center justify-between text-lg font-bold"><span>{t('sales.total')}</span><span>฿{money(total)}</span></div>
            <div className="mt-3 space-y-3">
              <div className="flex items-center justify-between"><h4 className="text-sm font-semibold">{t('sales.payment')}</h4><button type="button" onClick={() => setPayments([...effectivePayments, { method: 'bank_transfer', amount: '', amount_received: '' }])} disabled={!cart.length || payments.length >= 5} className="text-xs font-medium text-slate-600 underline disabled:opacity-40">{t('sales.addPayment')}</button></div>
              {effectivePayments.map((p, i) => <div key={i} className="grid grid-cols-2 gap-2 rounded-lg border border-slate-200 bg-white p-3">
                <select value={p.method} onChange={e => changePayment(i, { method: e.target.value, amount_received: '' })} className="rounded-md border border-slate-300 px-2 py-2 text-sm">{methods.map(m => <option key={m} value={m}>{t('sales.methods.' + m)}</option>)}</select>
                <input aria-label={t('sales.paymentAmount')} type="number" min="0.01" step="0.01" value={p.amount} readOnly={effectivePayments.length === 1} onChange={e => changePayment(i, { amount: e.target.value })} placeholder={t('sales.paymentAmount')} className="rounded-md border border-slate-300 px-2 py-2 text-sm" />
                {p.method === 'cash' && <input aria-label={t('sales.cashReceived')} type="number" min="0.01" step="0.01" value={p.amount_received} onChange={e => changePayment(i, { amount_received: e.target.value })} placeholder={t('sales.cashReceived')} className="col-span-2 rounded-md border border-slate-300 px-2 py-2 text-sm" />}
                {payments.length > 1 && <button type="button" onClick={() => setPayments(current => current.filter((_, index) => index !== i))} className="col-span-2 text-left text-xs text-rose-600 hover:underline">{t('sales.removePayment')}</button>}
              </div>)}
            </div>
          </div>
          <button type="submit" disabled={!canCreate || !cart.length || busy || !isOnline} className="w-full rounded-lg bg-slate-900 px-4 py-3 text-sm font-semibold text-white transition hover:bg-orange-600 disabled:cursor-not-allowed disabled:opacity-50">{busy ? t('sales.processing') : t('sales.completeSale')}</button>
          <p className="text-xs leading-5 text-slate-500">{t('sales.taxNotice')}</p>
          {!isOnline && <p className="text-xs text-amber-700">{t('sales.offlineCheckoutUnavailable')}</p>}
        </form>
      </div>
      <div className="border-t border-slate-200 pt-4"><h3 className="mb-3 font-semibold text-slate-900">{t('sales.recentSales')}</h3><div className="overflow-x-auto">
        <table className="w-full min-w-[520px] text-left text-sm"><thead className="text-xs uppercase tracking-wide text-slate-400"><tr><th className="pb-2">{t('sales.receipt')}</th><th className="pb-2">{t('sales.date')}</th><th className="pb-2 text-right">{t('sales.total')}</th><th className="pb-2 text-right">{t('sales.status')}</th></tr></thead>
          <tbody className="divide-y divide-slate-100">{recent.map(sale => <tr key={sale.id}><td className="py-2 font-medium"><button type="button" onClick={() => setSelectedSaleId(sale.id)} className="text-slate-900 underline decoration-slate-300 underline-offset-2 hover:decoration-slate-900">{sale.sale_no}</button></td><td className="py-2 text-slate-500">{new Date(sale.occurred_at).toLocaleString(i18n.language === 'th' ? 'th-TH' : 'en-US')}</td><td className="py-2 text-right font-medium">฿{money(Number(sale.grand_total))}</td><td className="py-2 text-right text-slate-500">{t("sales.statuses." + sale.status, { defaultValue: sale.status })}</td></tr>)}{!recent.length && <tr><td colSpan={4} className="py-5 text-center text-slate-500">{t('sales.noRecentSales')}</td></tr>}</tbody>
        </table>
      </div></div>
    </section>
    {selectedSaleId && <SaleReceiptDialog accessToken={accessToken} saleId={selectedSaleId} canRefund={canRefund} onClose={() => setSelectedSaleId(null)} onChanged={refresh} />}
    </>
  )
}
