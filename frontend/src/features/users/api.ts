import { AuthApiError } from '../../auth/api'

export interface ManagedUser {
  id: string
  username: string
  email: string | null
  display_name: string
  is_active: boolean
  password_reset_required: boolean
  roles: string[]
  created_at: string
  last_login_at: string | null
}

async function request<T>(path: string, token: string, init: RequestInit = {}): Promise<T> {
  const response = await fetch('/api/v1/users' + path, {
    ...init,
    credentials: 'same-origin',
    headers: {
      Authorization: `Bearer ${token}`,
      ...(init.body ? { 'Content-Type': 'application/json' } : {}),
      ...init.headers,
    },
  })
  if (!response.ok) {
    let message = 'Request failed'
    try {
      const body = (await response.json()) as { message?: string }
      if (body.message) message = body.message
    } catch {
      // Keep a generic error for non-JSON responses.
    }
    throw new AuthApiError(message, response.status)
  }
  if (response.status === 204) return undefined as T
  return (await response.json()) as T
}

export const listUsers = (token: string) => request<ManagedUser[]>('', token)
export const getUserDetail = (token: string, userId: string) => request<ManagedUser>("/" + userId, token)

export function createUser(
  token: string,
  input: { username: string; email: string; display_name: string; role_code: string; temporary_password: string },
) {
  return request<ManagedUser>('', token, { method: 'POST', body: JSON.stringify(input) })
}

export function updateUserProfile(token: string, userId: string, input: { display_name: string; email: string; reason: string }) {
  return request<void>(`/${userId}`, token, {
    method: 'PATCH',
    body: JSON.stringify(input),
  })
}

export function updateUserStatus(token: string, userId: string, is_active: boolean, reason: string) {
  return request<void>(`/${userId}/status`, token, {
    method: 'PATCH',
    body: JSON.stringify({ is_active, reason }),
  })
}

export function assignUserRole(token: string, userId: string, role_code: string, reason: string) {
  return request<void>(`/${userId}/role`, token, {
    method: 'PUT',
    body: JSON.stringify({ role_code, reason }),
  })
}

export async function resetUserPassword(token: string, userId: string, new_password: string, reason: string) {
  const response = await fetch(`/api/v1/auth/users/${userId}/password-reset`, {
    method: 'POST',
    credentials: 'same-origin',
    headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${token}` },
    body: JSON.stringify({ new_password, reason }),
  })
  if (!response.ok) {
    let message = 'Request failed'
    try {
      const body = (await response.json()) as { message?: string }
      if (body.message) message = body.message
    } catch {
      // Keep a generic error for non-JSON responses.
    }
    throw new AuthApiError(message, response.status)
  }
}
