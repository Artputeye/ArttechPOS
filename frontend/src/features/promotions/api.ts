import { AuthApiError } from '../../auth/api'

export interface Promotion {
  id: string
  promotion_type: 'display' | 'percent' | 'fixed' | 'bogo'
  title: string
  description: string | null
  image_url: string | null
  product_id: string | null
  buy_quantity: string | null
  get_quantity: string | null
  discount_value: string | null
  minimum_subtotal: string
  starts_at: string
  ends_at: string
  priority: number
  is_active: boolean
}
export type PromotionInput = Omit<Promotion, 'id'> & { id?: string }
async function request<T>(token: string | null, path: string, method = 'GET', body?: unknown): Promise<T> {
  const response = await fetch('/api/v1/promotions' + path, {
    method,
    credentials: 'same-origin',
    headers: { ...(token ? { Authorization: 'Bearer ' + token } : {}), ...(body === undefined ? {} : { 'Content-Type': 'application/json' }) },
    ...(body === undefined ? {} : { body: JSON.stringify(body) }),
  })
  if (!response.ok) {
    let message = 'Request failed'
    try { const error = await response.json() as { code?: string }; message = error.code ?? message } catch { /* safe fallback */ }
    throw new AuthApiError(message, response.status)
  }
  return await response.json() as T
}
export const listPromotions = (token: string) => request<Promotion[]>(token, '/')
export const savePromotion = (token: string, value: PromotionInput) => value.id
  ? request<Promotion>(token, '/' + encodeURIComponent(value.id), 'PUT', value)
  : request<Promotion>(token, '/', 'POST', value)
export const loadDisplayPromotions = () => request<Promotion[]>(null, '/display')
export const loadDiscountPromotions = () => request<Promotion[]>(null, '/discounts')
