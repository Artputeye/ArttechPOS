import { AuthApiError } from '../../auth/api'

export interface BusinessInput {
  legal_name: string
  trade_name: string
  tax_id: string
  head_office_code: string
  address_line: string
  subdistrict: string
  district: string
  province: string
  postal_code: string
  phone: string
  email: string
  promptpay_phone: string
  vat_registered: boolean
}

export interface BranchInput {
  branch_code: string
  name: string
  is_head_office: boolean
  address_line: string
  subdistrict: string
  district: string
  province: string
  postal_code: string
  phone: string
  email: string
}

export interface BusinessSetupPayload {
  business: BusinessInput
  branch: BranchInput
}

type NullableFields<T, K extends keyof T> = Omit<T, K> & { [P in K]: string | null }

export interface BusinessProfileRecord extends NullableFields<
  BusinessInput,
  'trade_name' | 'head_office_code' | 'subdistrict' | 'district' | 'province' | 'postal_code' | 'phone' | 'email' | 'promptpay_phone'
> {
  id: string
  default_currency: string
  created_at: string
  updated_at: string
}

export interface BranchProfileRecord extends NullableFields<
  BranchInput,
  'address_line' | 'subdistrict' | 'district' | 'province' | 'postal_code' | 'phone' | 'email'
> {
  id: string
  created_at: string
  updated_at: string
}

export interface BusinessSetupResponse {
  configured: boolean
  business: BusinessProfileRecord | null
  branch: BranchProfileRecord | null
}

async function request<T>(accessToken: string, body?: BusinessSetupPayload): Promise<T> {
  const response = await fetch('/api/v1/business', {
    method: body ? 'PUT' : 'GET',
    credentials: 'same-origin',
    headers: {
      Authorization: 'Bearer ' + accessToken,
      ...(body ? { 'Content-Type': 'application/json' } : {}),
    },
    ...(body ? { body: JSON.stringify(body) } : {}),
  })
  if (!response.ok) {
    let message = `Request failed (HTTP ${response.status})`
    try {
      const error = (await response.json()) as {
        code?: string
        message?: string
        error?: { code?: string; message?: string }
      }
      const detail = error.message ?? error.error?.message
      const code = error.code ?? error.error?.code
      if (detail) message = code ? `${detail} (${code}, HTTP ${response.status})` : `${detail} (HTTP ${response.status})`
    } catch {
      // Keep the HTTP status visible for non-JSON errors.
    }
    throw new AuthApiError(message, response.status)
  }
  return (await response.json()) as T
}

export const loadBusinessSetup = (token: string) => request<BusinessSetupResponse>(token)
export const saveBusinessSetup = (token: string, payload: BusinessSetupPayload) =>
  request<BusinessSetupResponse>(token, { ...payload, business: { ...payload.business, tax_id: payload.business.tax_id.replace(/[\s-]/g, ''), promptpay_phone: payload.business.promptpay_phone.replace(/[\s-]/g, ''), vat_registered: false } })
