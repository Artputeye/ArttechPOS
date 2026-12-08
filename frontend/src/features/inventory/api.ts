import { AuthApiError } from '../../auth/api'
import type { ProductRecord, ProductUnitRecord } from '../catalogue/api'

export interface StockBalance {
  product_id: string; sku: string; product_name: string; base_unit_code: string; base_unit_name: string; quantity_on_hand: string
}
export interface StockMovement {
  id: string; product_id: string; sku: string; product_name: string; movement_type: string; quantity_delta: string;
  entered_quantity: string | null; entered_unit_code: string | null; entered_unit_name: string | null;
  conversion_factor: string | null; base_unit_code: string | null; base_unit_name: string | null;
  unit_cost: string | null; source_type: string; source_id: string; occurred_at: string
}
async function request<T>(token: string, path: string, method = 'GET', body?: unknown): Promise<T> {
  const response = await fetch('/api/v1/inventory' + path, {
    method, credentials: 'same-origin',
    headers: { Authorization: 'Bearer ' + token, ...(body ? { 'Content-Type': 'application/json' } : {}) },
    ...(body ? { body: JSON.stringify(body) } : {}),
  })
  if (!response.ok) {
    let message = 'Request failed'
    try { const error = await response.json() as { message?: string }; if (error.message) message = error.message } catch { /* generic fallback */ }
    throw new AuthApiError(message, response.status)
  }
  return await response.json() as T
}
export const loadBalances = (token: string) => request<StockBalance[]>(token, '/balances')
export const loadMovements = (token: string) => request<StockMovement[]>(token, '/movements')
export const postReceipt = (token: string, body: {
  supplier_reference: string | null; notes: string | null;
  lines: Array<{ product_unit_id: string; quantity: string; unit_cost: string | null }>
}) => request<{ id: string; receipt_no: string; status: string }>(token, '/receipts', 'POST', body)
export const postAdjustment = (token: string, body: {
  reason: string; lines: Array<{ product_unit_id: string; direction: 'increase' | 'decrease'; quantity: string; note: string | null }>
}) => request<{ id: string; adjustment_no: string; status: string }>(token, '/adjustments', 'POST', body)
export type { ProductRecord, ProductUnitRecord }
