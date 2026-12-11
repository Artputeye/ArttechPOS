import { AuthApiError } from '../../auth/api'

export interface OfflineDevice {
  id: string
  device_code: string
  display_name: string
  platform: string
  assigned_user_id: string | null
  assigned_user_name: string | null
  registered_at: string
  last_seen_at: string | null
  last_snapshot_at: string | null
  revoked_at: string | null
}
export interface SignedCatalogueSnapshot {
  claims: {
    version: number
    snapshot_id: string
    user_id: string
    device_id: string
    issued_at: string
    expires_at: string
    catalogue: Array<{
      product_id: string
      product_unit_id: string
      sku: string
      product_name: string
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
    }>
  }
  signature: string
  signed_payload: string
}
export interface OfflinePasskeyRegistrationOptions {
  publicKey: {
    challenge: string
    rp: { id: string; name: string }
    user: { id: string; name: string; displayName: string }
    pubKeyCredParams: Array<{ type: 'public-key'; alg: number }>
    timeout?: number
    attestation?: string
    authenticatorSelection?: AuthenticatorSelectionCriteria
    excludeCredentials?: Array<{
      id: string
      type: 'public-key'
      transports?: AuthenticatorTransport[]
    }>
  }
}
export interface OfflinePasskey {
  id: string
  created_at: string
  last_used_at: string | null
  revoked_at: string | null
}
export interface OfflineAuthorizationGrant {
  claims: {
    version: number
    grant_id: string
    key_id: string
    user_id: string
    device_id: string
    device_public_key_x: string
    device_public_key_y: string
    passkey_id: string
    credential_id: string
    passkey_public_key_x: string
    passkey_public_key_y: string
    rp_id: string
    origin: string
    snapshot_id: string
    snapshot_payload_hash: string
    issued_at: string
    expires_at: string
    scopes: string[]
  }
  signature: string
  signed_payload: string
}
async function request<T>(token: string, path: string, method = 'GET', body?: unknown): Promise<T> {
  const response = await fetch('/api/v1/offline' + path, {
    method,
    credentials: 'same-origin',
    headers: {
      Authorization: 'Bearer ' + token,
      ...(body === undefined ? {} : { 'Content-Type': 'application/json' }),
    },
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
  if (response.status === 204) return undefined as T
  return await response.json() as T
}
export const listOfflineDevices = (token: string) => request<OfflineDevice[]>(token, '/devices')
export const listMyOfflineDevices = (token: string) => request<OfflineDevice[]>(token, '/devices/mine')
export const enrollOfflineDevice = (token: string, input: {
  device_code: string
  display_name: string
  assigned_user_id: string
  public_key_x: string
  public_key_y: string
}) => request<OfflineDevice>(token, '/devices', 'POST', input)
export const revokeOfflineDevice = (token: string, deviceId: string, reason: string) =>
  request<void>(token, '/devices/' + encodeURIComponent(deviceId) + '/revoke', 'POST', { reason })
export const createOfflineChallenge = (token: string, deviceId: string) =>
  request<{ challenge_id: string; nonce: string; expires_at: string }>(
    token, '/devices/' + encodeURIComponent(deviceId) + '/challenge', 'POST', {},
  )
export const issueOfflineSnapshot = (token: string, input: {
  device_id: string
  challenge_id: string
  signature: string
}) => request<SignedCatalogueSnapshot>(token, '/snapshots', 'POST', input)
export const verifyOfflineSnapshot = (token: string, snapshot: SignedCatalogueSnapshot) =>
  request<{ valid: boolean; snapshot_id: string; expires_at: string }>(token, '/snapshots/verify', 'POST', snapshot)

export const startOfflinePasskeyRegistration = (token: string, deviceId: string, currentPassword: string, deviceChallengeId: string, deviceSignature: string) =>
  request<{ ceremony_id: string; options: OfflinePasskeyRegistrationOptions; expires_at: string }>(
    token,
    '/devices/' + encodeURIComponent(deviceId) + '/passkeys/registration/start',
    'POST',
    { current_password: currentPassword, device_challenge_id: deviceChallengeId, device_signature: deviceSignature },
  )
export const finishOfflinePasskeyRegistration = (
  token: string,
  deviceId: string,
  input: { ceremony_id: string; credential: unknown },
) => request<OfflinePasskey>(
  token,
  '/devices/' + encodeURIComponent(deviceId) + '/passkeys/registration/finish',
  'POST',
  input,
)
export const listOfflinePasskeys = (token: string, deviceId: string) =>
  request<OfflinePasskey[]>(token, '/devices/' + encodeURIComponent(deviceId) + '/passkeys')
export const revokeOfflinePasskey = (token: string, deviceId: string, passkeyId: string) =>
  request<void>(
    token,
    '/devices/' + encodeURIComponent(deviceId) + '/passkeys/' + encodeURIComponent(passkeyId),
    'POST',
    {},
  )

export const issueOfflineAuthorizationGrant = (token: string, deviceId: string, snapshotId: string) =>
  request<OfflineAuthorizationGrant>(
    token,
    '/devices/' + encodeURIComponent(deviceId) + '/grants',
    'POST',
    { snapshot_id: snapshotId },
  )


export interface OfflineSaleSyncAcknowledgement {
  offline_sale_id: string
  accepted: boolean
  idempotent_replay: boolean
  sale_id: string
  sale_no: string
  accepted_at: string
}

export class OfflineSyncApiError extends Error {
  readonly status: number
  readonly code: string

  constructor(message: string, status: number, code: string) {
    super(message)
    this.name = 'OfflineSyncApiError'
    this.status = status
    this.code = code
  }
}

/** Grant- and device-signed endpoint; deliberately sends no bearer/refresh token. */
export async function syncOfflineSale(event: unknown): Promise<OfflineSaleSyncAcknowledgement> {
  const response = await fetch('/api/v1/sync/sales', {
    method: 'POST',
    credentials: 'same-origin',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(event),
  })
  let body: unknown
  try {
    body = await response.json()
  } catch {
    body = null
  }
  if (!response.ok) {
    const error = body && typeof body === 'object'
      ? body as { code?: string; message?: string }
      : {}
    throw new OfflineSyncApiError(
      error.message ?? error.code ?? 'Offline sale synchronization failed.',
      response.status,
      error.code ?? 'offline_sync_failed',
    )
  }
  return body as OfflineSaleSyncAcknowledgement
}
