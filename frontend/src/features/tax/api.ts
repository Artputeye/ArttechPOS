import { AuthApiError } from '../../auth/api'

export interface TaxConfiguration {
  id: string
  version: number
  vat_registration_status: 'not_registered' | 'registered'
  tax_calculation_mode: 'not_applicable' | 'vat_inclusive' | 'vat_exclusive'
  effective_at: string
  reason: string
  created_at: string
}
async function request<T>(token: string, method = 'GET', body?: unknown): Promise<T> {
  const response = await fetch('/api/v1/tax' + (method === 'GET' ? '/current' : '/'), {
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
    } catch { /* safe fallback */ }
    throw new AuthApiError(message, response.status)
  }
  return await response.json() as T
}
export const loadTaxConfiguration = (token: string) => request<TaxConfiguration>(token)
export const saveTaxConfiguration = (token: string, body: {
  vat_registration_status: 'not_registered' | 'registered'
  tax_calculation_mode: 'not_applicable' | 'vat_inclusive' | 'vat_exclusive'
  reason: string
}) => request<TaxConfiguration>(token, 'POST', body)
