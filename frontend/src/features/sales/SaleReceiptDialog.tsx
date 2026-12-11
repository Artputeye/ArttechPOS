import { useEffect, useState, type FormEvent } from 'react'
import { useTranslation } from 'react-i18next'
import { AuthApiError } from '../../auth/api'
import { loadSaleDetail, refundSale, voidSale, type SaleDetail } from './api'

type Props = {
  accessToken: string
  saleId: string
  canRefund: boolean
  onClose: () => void
  onChanged: () => Promise<void>
}
const money = (value: number) => value.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 })
export function SaleReceiptDialog({ accessToken, saleId, canRefund, onClose, onChanged }: Props) {
  const { t, i18n } = useTranslation()
  const [detail, setDetail] = useState<SaleDetail | null>(null)
  const [loading, setLoading] = useState(true)
  const [mode, setMode] = useState<'void' | 'refund' | null>(null)
  const [reason, setReason] = useState('')
  const [refundMethod, setRefundMethod] = useState('cash')
  const [quantities, setQuantities] = useState<Record<string, string>>({})
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [feedback, setFeedback] = useState('')

  const refresh = async () => setDetail(await loadSaleDetail(accessToken, saleId))
  useEffect(() => {
    let active = true
    void loadSaleDetail(accessToken, saleId).then(value => { if (active) setDetail(value) })
      .catch(() => { if (active) setError('sales.receiptLoadFailed') })
      .finally(() => { if (active) setLoading(false) })
    return () => { active = false }
  }, [accessToken, saleId])

  const submitAdjustment = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault()
    if (!detail || !mode) return
    setError('')
    setFeedback('')
    setBusy(true)
    try {
      if (mode === 'void') {
        await voidSale(accessToken, saleId, {
          idempotency_key: crypto.randomUUID(),
          reason: reason.trim(),
          refund_method: refundMethod,
        })
      } else {
        const lines = detail.lines
          .filter(line => Number(quantities[line.id] || 0) > 0)
          .map(line => ({ sale_item_id: line.id, quantity: quantities[line.id] }))
        if (!lines.length) { setError('sales.refundQuantityRequired'); setBusy(false); return }
        await refundSale(accessToken, saleId, {
          idempotency_key: crypto.randomUUID(),
          reason: reason.trim(),
          refund_method: refundMethod,
          lines,
        })
      }
      await refresh()
      await onChanged()
      setMode(null)
      setReason('')
      setQuantities({})
      setFeedback('sales.adjustmentSaved')
    } catch (caught) {
      if (caught instanceof AuthApiError && caught.status === 409) setError('sales.adjustmentConflict')
      else setError('sales.adjustmentFailed')
    } finally { setBusy(false) }
  }

  if (loading) return <div className="fixed inset-0 z-50 grid place-items-center bg-slate-950/40 p-4"><div className="rounded-xl bg-white p-6 text-sm text-slate-500">{t('sales.loadingReceipt')}</div></div>
  if (!detail) return <div className="fixed inset-0 z-50 grid place-items-center bg-slate-950/40 p-4"><div className="w-full max-w-md rounded-xl bg-white p-6"><p role="alert" className="text-sm text-rose-700">{t(error || 'sales.receiptLoadFailed')}</p><button type="button" onClick={onClose} className="mt-4 rounded-lg border px-4 py-2 text-sm">{t('users.close')}</button></div></div>
  const { sale, identity, lines, payments, adjustments } = detail
  return (
    <div className="fixed inset-0 z-50 overflow-y-auto bg-slate-950/50 p-3 sm:p-6" role="dialog" aria-modal="true" aria-label={t('sales.receiptDetail')}>
      <style>{'@media print { body * { visibility: hidden !important; } #pos-receipt-print, #pos-receipt-print * { visibility: visible !important; } #pos-receipt-print { position: absolute; left: 0; top: 0; width: 80mm; padding: 4mm; color: #000; background: #fff; } .no-print { display: none !important; } }'}</style>
      <div className="mx-auto my-4 w-full max-w-2xl rounded-xl bg-white p-5 shadow-xl sm:p-7">
        <div className="no-print mb-4 flex flex-wrap items-center justify-between gap-2">
          <h2 className="text-lg font-semibold text-slate-900">{t('sales.receiptDetail')}</h2>
          <div className="flex gap-2">
            <button type="button" onClick={() => window.print()} className="rounded-lg bg-slate-900 px-3 py-2 text-sm font-semibold text-white">{t('sales.printReceipt')}</button>
            <button type="button" onClick={onClose} className="rounded-lg border border-slate-300 px-3 py-2 text-sm">{t('users.close')}</button>
          </div>
        </div>
        <div id="pos-receipt-print" className="mx-auto max-w-sm space-y-3 text-sm text-slate-800">
          <header className="border-b border-dashed border-slate-400 pb-3 text-center">
            <h3 className="text-lg font-bold">{identity.business_trade_name || identity.business_legal_name || t('sales.businessNameUnavailable')}</h3>
            {identity.business_trade_name && identity.business_legal_name && <p className="text-xs">{identity.business_legal_name}</p>}
            {identity.business_tax_id && <p className="text-xs">{t('sales.taxId')}: {identity.business_tax_id}</p>}
            {identity.business_address && <p className="text-xs">{identity.business_address}</p>}
            <p className="mt-2 font-semibold">{t('sales.receipt')}</p>
            <p className="text-xs">{sale.sale_no}</p>
          </header>
          <div className="space-y-1 text-xs">
            <p>{t('sales.date')}: {new Date(sale.occurred_at).toLocaleString(i18n.language === 'th' ? 'th-TH' : 'en-US')}</p>
            {identity.branch_name && <p>{t('sales.branch')}: {identity.branch_name} ({identity.branch_code})</p>}
            {identity.branch_address && <p>{identity.branch_address}</p>}
            {identity.cashier_display_name && <p>{t('sales.cashier')}: {identity.cashier_display_name}</p>}
            <p>{t('sales.status')}: {t('sales.statuses.' + sale.status, { defaultValue: sale.status })}</p>
          </div>
          <table className="w-full border-y border-dashed border-slate-400 text-xs">
            <thead><tr><th className="py-2 text-left">{t('sales.product')}</th><th className="py-2 text-right">{t('sales.quantity')}</th><th className="py-2 text-right">{t('sales.amount')}</th></tr></thead>
            <tbody>{lines.map(line => <tr key={line.id}><td className="py-1 pr-2">{line.product_name}<div className="text-[10px] text-slate-500">{line.sku} · {line.unit_price}</div></td><td className="py-1 text-right">{line.entered_quantity} {line.entered_unit_code}</td><td className="py-1 text-right">{money(Number(line.line_total))}</td></tr>)}</tbody>
          </table>
          <div className="space-y-1 border-b border-dashed border-slate-400 pb-3 text-xs">
            <div className="flex justify-between"><span>{t('sales.subtotal')}</span><span>{money(Number(sale.subtotal))}</span></div>
            {Number(sale.discount_total) > 0 && <div className="flex justify-between text-emerald-700"><span>{sale.promotion_title_snapshot || t('sales.discount')}</span><span>−{money(Number(sale.discount_total))}</span></div>}
            <div className="flex justify-between font-bold text-sm"><span>{t('sales.total')}</span><span>{money(Number(sale.grand_total))} THB</span></div>
            <p>{t('sales.vatNotCharged')}</p>
          </div>
          <div className="space-y-1 text-xs">
            <p className="font-semibold">{t('sales.payment')}</p>
            {payments.map((payment,index) => <div key={index} className="flex justify-between"><span>{t('sales.methods.' + payment.method, { defaultValue: payment.method })}</span><span>{money(Number(payment.amount))}</span></div>)}
          </div>
          {adjustments.length > 0 && <div className="space-y-1 border-t border-dashed border-slate-400 pt-2 text-xs">
            <p className="font-semibold">{t('sales.adjustments')}</p>
            {adjustments.map(item => <div key={item.adjustment_no}><p>{item.adjustment_no} · {t('sales.adjustmentTypes.' + item.adjustment_type)}</p><p>{item.reason} · {money(Number(item.refund_total))}</p></div>)}
          </div>}
          <footer className="border-t border-dashed border-slate-400 pt-3 text-center text-xs">{t('sales.thankYou')}</footer>
        </div>

        <div className="no-print mt-5 space-y-3">
          {feedback && <p role="status" className="text-sm text-emerald-700">{t(feedback)}</p>}
          {error && <p role="alert" className="text-sm text-rose-700">{t(error)}</p>}
          {canRefund && sale.status === 'posted' && !mode && <div className="flex flex-wrap gap-2 border-t border-slate-200 pt-4">
            <button type="button" onClick={() => setMode('refund')} className="rounded-lg border border-slate-300 px-3 py-2 text-sm font-medium">{t('sales.refundItems')}</button>
            <button type="button" onClick={() => setMode('void')} className="rounded-lg border border-rose-300 px-3 py-2 text-sm font-medium text-rose-700">{t('sales.voidSale')}</button>
          </div>}
          {mode && <form onSubmit={submitAdjustment} className="space-y-3 rounded-lg border border-slate-200 bg-slate-50 p-4">
            <h3 className="font-semibold">{mode === 'void' ? t('sales.voidSale') : t('sales.refundItems')}</h3>
            {mode === 'refund' && <div className="space-y-2">
              {lines.map(line => <label key={line.id} className="flex items-center justify-between gap-3 text-sm">
                <span>{line.product_name} <span className="text-xs text-slate-500">({t('sales.sold')}: {line.entered_quantity} {line.entered_unit_code})</span></span>
                <input type="number" min="0" max={line.entered_quantity} step="0.0001" value={quantities[line.id] || ''} onChange={event => setQuantities(current => ({ ...current, [line.id]: event.target.value }))} aria-label={t('sales.returnQuantity', { product: line.product_name })} className="w-24 rounded-md border border-slate-300 bg-white px-2 py-1.5 text-right" />
              </label>)}
            </div>}
            <label className="block text-sm font-medium">{t('sales.refundMethod')}
              <select value={refundMethod} onChange={event => setRefundMethod(event.target.value)} className="mt-1 w-full rounded-md border border-slate-300 bg-white px-3 py-2">
                <option value="cash">{t('sales.methods.cash')}</option>
                <option value="bank_transfer">{t('sales.methods.bank_transfer')}</option>
                <option value="promptpay_qr">{t('sales.methods.promptpay_qr')}</option>
                <option value="credit_debit_card">{t('sales.methods.credit_debit_card')}</option>
                <option value="e_wallet">{t('sales.methods.e_wallet')}</option>
              </select>
            </label>
            <label className="block text-sm font-medium">{t('sales.adjustmentReason')}
              <textarea required minLength={10} maxLength={500} rows={2} value={reason} onChange={event => setReason(event.target.value)} className="mt-1 w-full rounded-md border border-slate-300 bg-white px-3 py-2" />
            </label>
            <div className="flex gap-2">
              <button type="submit" disabled={busy || reason.trim().length < 10} className="rounded-lg bg-slate-900 px-4 py-2 text-sm font-semibold text-white disabled:opacity-50">{busy ? t('sales.processing') : t('sales.confirmAdjustment')}</button>
              <button type="button" onClick={() => setMode(null)} disabled={busy} className="rounded-lg border border-slate-300 px-4 py-2 text-sm">{t('users.close')}</button>
            </div>
          </form>}
        </div>
      </div>
    </div>
  )
}
