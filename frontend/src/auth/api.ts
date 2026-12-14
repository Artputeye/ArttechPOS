export interface AuthUser {
  id: string
  username: string
  display_name: string
  roles: string[]
  permissions: string[]
  password_reset_required: boolean
}

export interface AuthSession {
  access_token: string
  token_type: 'Bearer'
  expires_in: number
  user: AuthUser
}

interface ApiErrorBody {
  code?: string
  message?: string
}

export class AuthApiError extends Error {
  readonly status: number

  constructor(message: string, status: number) {
    super(message)
    this.status = status
    this.name = 'AuthApiError'
  }
}

const AUTH_BASE = '/api/v1/auth'
let refreshInFlight: Promise<AuthSession> | null = null

async function readError(response: Response): Promise<AuthApiError> {
  let message = 'Request failed'
  try {
    const body = (await response.json()) as ApiErrorBody
    if (body.code === 'unauthorized') message = 'unauthorized'
    else if (body.code === 'request_rejected') message = 'requestRejected'
    else if (body.message) message = body.message
  } catch {
    // Keep a safe generic error when the response is not JSON.
  }
  return new AuthApiError(message, response.status)
}

async function parseSession(response: Response): Promise<AuthSession> {
  if (!response.ok) throw await readError(response)
  return (await response.json()) as AuthSession
}

export async function login(username: string, password: string): Promise<AuthSession> {
  const response = await fetch(`${AUTH_BASE}/login`, {
    method: 'POST',
    credentials: 'same-origin',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ username, password }),
  })
  return parseSession(response)
}

export function refreshSession(): Promise<AuthSession> {
  if (!refreshInFlight) {
    refreshInFlight = fetch(`${AUTH_BASE}/refresh`, {
      method: 'POST',
      credentials: 'same-origin',
      headers: { 'X-ArttechPOS-Request': '1' },
    })
      .then(parseSession)
      .finally(() => {
        refreshInFlight = null
      })
  }
  return refreshInFlight
}

export async function logout(): Promise<void> {
  if (refreshInFlight) {
    try {
      await refreshInFlight
    } catch {
      // Continue to revoke any refresh cookie that remains on the browser.
    }
  }
  const response = await fetch(`${AUTH_BASE}/logout`, {
    method: 'POST',
    credentials: 'same-origin',
    headers: { 'X-ArttechPOS-Request': '1' },
  })
  if (!response.ok) throw await readError(response)
}

export async function changePassword(
  accessToken: string,
  currentPassword: string,
  newPassword: string,
): Promise<void> {
  const response = await fetch(AUTH_BASE + '/password/change', {
    method: 'POST',
    credentials: 'same-origin',
    headers: {
      'Content-Type': 'application/json',
      Authorization: 'Bearer ' + accessToken,
    },
    body: JSON.stringify({ current_password: currentPassword, new_password: newPassword }),
  })
  if (!response.ok) throw await readError(response)
}
export async function updateDisplayName(accessToken: string, displayName: string): Promise<AuthUser> {
  const response = await fetch(`${AUTH_BASE}/me`, {
    method: 'PATCH',
    credentials: 'same-origin',
    headers: {
      'Content-Type': 'application/json',
      Authorization: `Bearer ${accessToken}`,
    },
    body: JSON.stringify({ display_name: displayName }),
  })
  if (!response.ok) throw await readError(response)
  return (await response.json()) as AuthUser
}

export async function getCurrentUser(accessToken: string): Promise<AuthUser> {
  const response = await fetch(`${AUTH_BASE}/me`, {
    method: 'GET',
    credentials: 'same-origin',
    headers: { Authorization: `Bearer ${accessToken}` },
  })
  if (!response.ok) throw await readError(response)
  return (await response.json()) as AuthUser
}
