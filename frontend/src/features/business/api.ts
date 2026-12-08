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
  'trade_name' | 'head_office_code' | 'subdistrict' | 'district' | 'province' | 'postal_code' | 'phone' | 'email'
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
  const response = await fetch('/api/v1/business/', {
    method: body ? 'PUT' : 'GET',
    credentials: 'same-origin',
    headers: {
      Authorization: 'Bearer ' + accessToken,
      ...(body ? { 'Content-Type': 'application/json' } : {}),
    },
    ...(body ? { body: JSON.stringify(body) } : {}),
  })
  if (!response.ok) {
    let message = 'Request failed'
    try {
      const error = (await response.json()) as { message?: string }
      if (error.message) message = error.message
    } catch {
      // Keep a generic message for non-JSON errors.
    }
    throw new AuthApiError(message, response.status)
  }
  return (await response.json()) as T
}

export const loadBusinessSetup = (token: string) => request<BusinessSetupResponse>(token)
export const saveBusinessSetup = (token: string, payload: BusinessSetupPayload) =>
  request<BusinessSetupResponse>(token, payload)
