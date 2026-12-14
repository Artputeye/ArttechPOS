import { useEffect, useState, type FormEvent } from 'react'
import { useTranslation } from 'react-i18next'
import { loadProducts, loadProductUnits, type ProductRecord, type ProductUnitRecord } from '../catalogue/api'
import { loadBalances, loadMovements, postAdjustment, postReceipt, type StockBalance, type StockMovement } from './api'

interface Props { accessToken: string; canManage: boolean }
function ProductSearchField({ products, onChange, label, inputClass }: { products: ProductRecord[]; onChange: (id: string) => void; label: string; inputClass: string }) {
  const { t } = useTranslation()
  const [query, setQuery] = useState('')
  const [open, setOpen] = useState(false)
  const normalized = query.trim().toLocaleLowerCase()
  const matches = products.filter((product) => !normalized || [product.name, product.sku, product.barcode ?? ''].some((field) => field.toLocaleLowerCase().includes(normalized))).slice(0, 12)

  return <label className="relative block text-xs font-medium text-slate-600">{label}
    <input
      className={inputClass}
      required
      value={query}
      placeholder={t('inventory.searchProduct')}
      autoComplete="off"
      onFocus={() => setOpen(true)}
      onBlur={() => setOpen(false)}
      onChange={(event) => { setQuery(event.target.value); onChange(''); setOpen(true) }}
      aria-expanded={open && matches.length > 0}
      aria-autocomplete="list"
    />
    {open && <div className="absolute z-30 mt-1 max-h-64 w-full overflow-y-auto rounded-lg border border-slate-200 bg-white py-1 shadow-lg">
      {matches.length > 0 ? matches.map((product) => <button
        key={product.id}
        type="button"
        className="flex w-full flex-col px-3 py-2 text-left hover:bg-orange-50 focus:bg-orange-50 focus:outline-none"
        onMouseDown={(event) => event.preventDefault()}
        onClick={() => { onChange(product.id); setQuery(product.name); setOpen(false) }}
      >
        <span className="text-sm font-medium text-slate-800">{product.name}</span>
        <span className="text-xs text-slate-500">{product.sku}{product.barcode ? ' · ' + product.barcode : ''}</span>
      </button>) : <p className="px-3 py-3 text-xs text-slate-500">{t('inventory.noSearchResults')}</p>}
      {matches.length === 12 && <p className="border-t border-slate-100 px-3 py-2 text-[11px] text-slate-400">{t('inventory.searchHint')}</p>}
    </div>}
  </label>
}

export function InventoryManagement({ accessToken, canManage }: Props) {
  const { t, i18n } = useTranslation()
  const [products, setProducts] = useState<ProductRecord[]>([])
  const [balances, setBalances] = useState<StockBalance[]>([])
  const [movements, setMovements] = useState<StockMovement[]>([])
  const [receiptProduct, setReceiptProduct] = useState('')
  const [receiptUnits, setReceiptUnits] = useState<ProductUnitRecord[]>([])
  const [receiptUnit, setReceiptUnit] = useState('')
  const [receiptQuantity, setReceiptQuantity] = useState('1')
  const [unitCost, setUnitCost] = useState('')
  const [supplierReference, setSupplierReference] = useState('')
  const [adjustProduct, setAdjustProduct] = useState('')
  const [adjustUnits, setAdjustUnits] = useState<ProductUnitRecord[]>([])
  const [adjustUnit, setAdjustUnit] = useState('')
  const [adjustQuantity, setAdjustQuantity] = useState('1')
  const [direction, setDirection] = useState<'increase' | 'decrease'>('increase')
  const [reason, setReason] = useState('')
  const [loading, setLoading] = useState(true)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [feedback, setFeedback] = useState('')

  async function refresh() {
    const [b, m] = await Promise.all([loadBalances(accessToken), loadMovements(accessToken)])
    setBalances(b); setMovements(m)
  }
  useEffect(() => {
    let active = true
    void Promise.all([loadProducts(accessToken), loadBalances(accessToken), loadMovements(accessToken)])
      .then(([p, b, m]) => {
        if (!active) return
        const stock = p.filter((item) => item.track_stock && item.is_active)
        setProducts(stock); setBalances(b); setMovements(m)
      })
      .catch((e: unknown) => { if (active) setError(e instanceof Error ? e.message : t('inventory.loadFailed')) })
      .finally(() => { if (active) setLoading(false) })
    return () => { active = false }
  }, [accessToken, t])

  useEffect(() => {
    if (!receiptProduct) return
    let active = true
    void loadProductUnits(accessToken, receiptProduct).then((rows) => {
      if (!active) return
      const eligible = rows.filter((row) => row.can_purchase || row.is_base_unit)
      setReceiptUnits(eligible); setReceiptUnit(eligible.find((row) => row.can_purchase)?.id || eligible[0]?.id || '')
    }).catch((e: unknown) => { if (active) setError(e instanceof Error ? e.message : t('inventory.loadFailed')) })
    return () => { active = false }
  }, [accessToken, receiptProduct, t])

  useEffect(() => {
    if (!adjustProduct) return
    let active = true
    void loadProductUnits(accessToken, adjustProduct).then((rows) => {
      if (!active) return
      setAdjustUnits(rows); setAdjustUnit(rows.find((row) => row.is_base_unit)?.id || rows[0]?.id || '')
    }).catch((e: unknown) => { if (active) setError(e instanceof Error ? e.message : t('inventory.loadFailed')) })
    return () => { active = false }
  }, [accessToken, adjustProduct, t])

  async function submitReceipt(event: FormEvent<HTMLFormElement>) {
    event.preventDefault(); setBusy(true); setError(''); setFeedback('')
    try {
      const result = await postReceipt(accessToken, {
        supplier_reference: supplierReference.trim() || null, notes: null,
        lines: [{ product_unit_id: receiptUnit, quantity: receiptQuantity, unit_cost: unitCost.trim() || null }],
      })
      await refresh(); setReceiptQuantity('1'); setUnitCost(''); setSupplierReference('')
      setFeedback(t('inventory.receiptPosted', { number: result.receipt_no }))
    } catch (e) { setError(e instanceof Error ? e.message : t('inventory.saveFailed')) }
    finally { setBusy(false) }
  }
  async function submitAdjustment(event: FormEvent<HTMLFormElement>) {
    event.preventDefault(); setBusy(true); setError(''); setFeedback('')
    try {
      const result = await postAdjustment(accessToken, {
        reason, lines: [{ product_unit_id: adjustUnit, direction, quantity: adjustQuantity, note: null }],
      })
      await refresh(); setAdjustQuantity('1'); setReason('')
      setFeedback(t('inventory.adjustmentPosted', { number: result.adjustment_no }))
    } catch (e) { setError(e instanceof Error ? e.message : t('inventory.saveFailed')) }
    finally { setBusy(false) }
  }
  const input = 'mt-1 w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900 outline-none focus:border-slate-500 focus:ring-2 focus:ring-slate-200'
  const label = 'block text-xs font-medium text-slate-600'
  const button = 'rounded-lg bg-slate-900 px-4 py-2.5 text-sm font-medium text-white hover:bg-orange-600 disabled:opacity-50'

  return <section className="mt-6 rounded-2xl border border-slate-200 bg-white p-5 shadow-sm sm:p-6">
    <div><p className="text-xs font-semibold uppercase tracking-[0.16em] text-slate-500">{t('inventory.eyebrow')}</p><h2 className="mt-1 text-lg font-semibold text-slate-900">{t('inventory.title')}</h2><p className="mt-1 text-sm text-slate-500">{t('inventory.description')}</p></div>
    {loading ? <p className="mt-5 text-sm text-slate-500">{t('inventory.loading')}</p> : <>
      {canManage && <div className="mt-5 grid gap-4 lg:grid-cols-2">
        <form onSubmit={submitReceipt} className="rounded-lg border border-slate-200 p-4">
          <h3 className="text-sm font-semibold text-slate-800">{t('inventory.receiveStock')}</h3>
          <div className="mt-3 grid gap-3 sm:grid-cols-2">
            <ProductSearchField products={products} onChange={setReceiptProduct} label={t('inventory.product')} inputClass={input}/>
            <label className={label}>{t('inventory.receivingUnit')}<select className={input} required value={receiptUnit} onChange={(e) => setReceiptUnit(e.target.value)}>{receiptUnits.map((u) => <option key={u.id} value={u.id}>{u.unit_name} ({u.unit_code})</option>)}</select></label>
            <label className={label}>{t('inventory.quantity')}<input className={input} required inputMode="decimal" value={receiptQuantity} onChange={(e) => setReceiptQuantity(e.target.value)}/></label>
            <label className={label}>{t('inventory.unitCost')}<input className={input} inputMode="decimal" value={unitCost} onChange={(e) => setUnitCost(e.target.value)}/></label>
            <label className={label + ' sm:col-span-2'}>{t('inventory.supplierReference')}<input className={input} value={supplierReference} onChange={(e) => setSupplierReference(e.target.value)} maxLength={120}/></label>
          </div>
          <p className="mt-3 text-xs text-slate-500">{t('inventory.receivingHint')}</p>
          <div className="mt-4 flex justify-end"><button className={button} disabled={busy || !receiptUnit}>{busy ? t('inventory.posting') : t('inventory.postReceipt')}</button></div>
        </form>
        <form onSubmit={submitAdjustment} className="rounded-lg border border-slate-200 p-4">
          <h3 className="text-sm font-semibold text-slate-800">{t('inventory.adjustStock')}</h3>
          <div className="mt-3 grid gap-3 sm:grid-cols-2">
            <ProductSearchField products={products} onChange={setAdjustProduct} label={t('inventory.product')} inputClass={input}/>
            <label className={label}>{t('inventory.adjustmentUnit')}<select className={input} required value={adjustUnit} onChange={(e) => setAdjustUnit(e.target.value)}>{adjustUnits.map((u) => <option key={u.id} value={u.id}>{u.unit_name} ({u.unit_code})</option>)}</select></label>
            <label className={label}>{t('inventory.direction')}<select className={input} value={direction} onChange={(e) => setDirection(e.target.value as 'increase' | 'decrease')}><option value="increase">{t('inventory.increase')}</option><option value="decrease">{t('inventory.decrease')}</option></select></label>
            <label className={label}>{t('inventory.quantity')}<input className={input} required inputMode="decimal" value={adjustQuantity} onChange={(e) => setAdjustQuantity(e.target.value)}/></label>
            <label className={label + ' sm:col-span-2'}>{t('inventory.reason')}<input className={input} required minLength={5} maxLength={500} value={reason} onChange={(e) => setReason(e.target.value)}/></label>
          </div>
          <p className="mt-3 text-xs text-slate-500">{t('inventory.adjustmentHint')}</p>
          <div className="mt-4 flex justify-end"><button className={button} disabled={busy || !adjustUnit}>{busy ? t('inventory.posting') : t('inventory.postAdjustment')}</button></div>
        </form>
      </div>}
      {error && <p role="alert" className="mt-4 rounded-lg bg-rose-50 px-3 py-2 text-sm text-rose-700">{error}</p>}
      {feedback && <p role="status" className="mt-4 rounded-lg bg-emerald-50 px-3 py-2 text-sm text-emerald-700">{feedback}</p>}
      <div className="mt-5"><h3 className="text-sm font-semibold text-slate-800">{t('inventory.stockBalances')}</h3>
        <div className="mt-2 overflow-x-auto"><table className="w-full min-w-[520px] text-left text-sm"><thead><tr className="border-b border-slate-200 text-xs text-slate-500"><th className="py-2 pr-3">{t('inventory.product')}</th><th className="py-2 pr-3">{t('inventory.sku')}</th><th className="py-2 pr-3">{t('inventory.baseUnit')}</th><th className="py-2 text-right">{t('inventory.onHand')}</th></tr></thead><tbody>{balances.map((b) => <tr key={b.product_id} className="border-b border-slate-100"><td className="py-3 pr-3 font-medium text-slate-800">{b.product_name}</td><td className="py-3 pr-3 font-mono text-xs">{b.sku}</td><td className="py-3 pr-3">{b.base_unit_name}</td><td className="py-3 text-right tabular-nums">{b.quantity_on_hand}</td></tr>)}</tbody></table>{balances.length === 0 && <p className="py-5 text-center text-sm text-slate-500">{t('inventory.noStock')}</p>}</div>
      </div>
      <div className="mt-6"><h3 className="text-sm font-semibold text-slate-800">{t('inventory.recentMovements')}</h3>
        <div className="mt-2 overflow-x-auto"><table className="w-full min-w-[720px] text-left text-sm"><thead><tr className="border-b border-slate-200 text-xs text-slate-500"><th className="py-2 pr-3">{t('inventory.date')}</th><th className="py-2 pr-3">{t('inventory.product')}</th><th className="py-2 pr-3">{t('inventory.type')}</th><th className="py-2 pr-3 text-right">{t('inventory.entered')}</th><th className="py-2 text-right">{t('inventory.baseDelta')}</th></tr></thead><tbody>{movements.map((m) => <tr key={m.id} className="border-b border-slate-100"><td className="py-3 pr-3 whitespace-nowrap text-xs text-slate-500">{new Date(m.occurred_at).toLocaleString(i18n.language === 'th' ? 'th-TH' : 'en-US')}</td><td className="py-3 pr-3">{m.product_name}</td><td className="py-3 pr-3">{t('inventory.' + m.movement_type, { defaultValue: m.movement_type })}</td><td className="py-3 pr-3 text-right tabular-nums">{m.entered_quantity ?? '—'} {m.entered_unit_code ?? ''}</td><td className="py-3 text-right tabular-nums">{m.quantity_delta} {m.base_unit_code ?? ''}</td></tr>)}</tbody></table>{movements.length === 0 && <p className="py-5 text-center text-sm text-slate-500">{t('inventory.noMovements')}</p>}</div>
      </div>
    </>}
  </section>
}
