import { AuthApiError } from '../../auth/api'
import { loadDiscountPromotions } from '../promotions/api'
export { loadDiscountPromotions }

export interface SellableProduct {
  product_id: string
  product_unit_id: string
  sku: string
  product_name: string
  image_url: string | null
  barcode: string | null
  unit_code: string
  unit_name: string
  unit_precision: number
  conversion_factor: string
  base_unit_code: string
  base_unit_name: string
  base_precision: number
  quantity_on_hand: string
  unit_price: string
  track_stock: boolean
}
export interface SaleSummary {
  id: string
  sale_no: string
  status: string
  currency: string
  subtotal: string
  discount_total: string
  tax_total: string
  grand_total: string
  promotion_title_snapshot: string | null
  tax_status: string
  occurred_at: string
}
export interface CheckoutResult {
  sale: SaleSummary
  payments: Array<{ method: string; amount: string; amount_received: string | null; change_amount: string }>
  idempotent_replay: boolean
}
async function request<T>(token: string, path: string, method = 'GET', body?: unknown): Promise<T> {
  const response = await fetch('/api/v1/sales' + path, {
    method,
    credentials: 'same-origin',
    headers: { Authorization: 'Bearer ' + token, ...(body === undefined ? {} : { 'Content-Type': 'application/json' }) },
    ...(body === undefined ? {} : { body: JSON.stringify(body) }),
  })
  if (!response.ok) {
    let message = 'Request failed'
    try {
      const error = await response.json() as { code?: string; message?: string }
      message = error.code ?? error.message ?? message
    } catch { /* use safe fallback */ }
    throw new AuthApiError(message, response.status)
  }
  return await response.json() as T
}
export const loadSellableProducts = (token: string, query = '') => request<SellableProduct[]>(token, '/products' + (query ? '?q=' + encodeURIComponent(query) : ''))
export const loadRecentSales = (token: string) => request<SaleSummary[]>(token, '/recent')
export const checkout = (token: string, body: {
  idempotency_key: string
  lines: Array<{ product_unit_id: string; quantity: string }>
  payments: Array<{ method: string; amount: string; amount_received?: string }>
}) => request<CheckoutResult>(token, '/checkout', 'POST', body)

export interface SaleDetail {
  sale: SaleSummary
  identity: {
    business_legal_name: string | null
    business_trade_name: string | null
    business_tax_id: string | null
    business_address: string | null
    branch_code: string | null
    branch_name: string | null
    branch_address: string | null
    cashier_display_name: string | null
  }
  lines: Array<{
    id: string
    product_name: string
    sku: string
    entered_quantity: string
    entered_unit_code: string
    entered_unit_name: string
    unit_price: string
    line_total: string
  }>
  payments: Array<{ method: string; amount: string; amount_received: string | null; change_amount: string }>
  adjustments: Array<{
    adjustment_no: string
    adjustment_type: string
    reason: string
    refund_total: string
    occurred_at: string
  }>
}
export const loadSaleDetail = (token: string, saleId: string) => request<SaleDetail>(token, '/' + encodeURIComponent(saleId))
export const voidSale = (token: string, saleId: string, body: {
  idempotency_key: string; reason: string; refund_method: string
}) => request<SaleDetail>(token, '/' + encodeURIComponent(saleId) + '/void', 'POST', body)
export const refundSale = (token: string, saleId: string, body: {
  idempotency_key: string; reason: string; refund_method: string
  lines: Array<{ sale_item_id: string; quantity: string }>
}) => request<SaleDetail>(token, '/' + encodeURIComponent(saleId) + '/refund', 'POST', body)
