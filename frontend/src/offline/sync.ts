import {
  acknowledgeOfflineSale,
  claimOutboxEvent,
  getPendingOutbox,
  markOutboxAttempt,
  offlineDb,
  type OfflineSalePayload,
  type OfflineSaleRecord,
} from './db'
import {
  loadLatestStoredOfflineAuthorizationGrant,
  loadOfflineGrantTrustedKeys,
  verifyOfflineAuthorizationGrant,
  type OfflineGrantTrustedKey,
} from './grant'
import {
  OfflineSyncApiError,
  syncOfflineSale,
  type OfflineSaleSyncAcknowledgement,
} from '../features/offline/api'

interface CanonicalOfflineSalePayload {
  idempotency_key: string
  lines: Array<{ product_unit_id: string; quantity: string }>
  payments: Array<{ method: string; amount: string; amount_received: string | null }>
  occurred_at: string
}

export interface OfflineSyncReport {
  accepted: number
  blocked: number
  retrying: number
  skipped: number
}

function encodeBase64Url(bytes: Uint8Array): string {
  let binary = ''
  for (const byte of bytes) binary += String.fromCharCode(byte)
  return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/g, '')
}

function canonicalUtcTimestamp(value: string): string {
  const date = new Date(value)
  if (!Number.isFinite(date.getTime())) throw new Error('Offline sale occurrence time is invalid.')
  return date.toISOString()
}

function canonicalPayload(payload: OfflineSalePayload): CanonicalOfflineSalePayload {
  return {
    idempotency_key: payload.idempotency_key,
    lines: payload.lines.map(line => ({
      product_unit_id: line.product_unit_id,
      quantity: line.quantity.trim(),
    })),
    payments: payload.payments.map(payment => ({
      method: payment.method.trim().toLowerCase(),
      amount: payment.amount.trim(),
      amount_received: payment.amount_received?.trim() ?? null,
    })),
    occurred_at: canonicalUtcTimestamp(payload.occurred_at),
  }
}

async function buildSignedEvent(
  sale: OfflineSaleRecord,
  userId: string,
  deviceId: string,
  now: number,
  trustedKeys: Record<string, OfflineGrantTrustedKey>,
): Promise<{
  offline_sale_id: string
  payload: CanonicalOfflineSalePayload
  grant: { claims: unknown; signature: string; signed_payload: string }
  device_signature: string
}> {
  if (sale.user_id !== userId || sale.device_id !== deviceId) {
    throw new Error('Offline sale is not bound to the active user and device.')
  }
  if (sale.id !== sale.payload.idempotency_key) {
    throw new Error('Offline sale idempotency key does not match its event ID.')
  }
  if (sale.expires_at <= now) throw new Error('Offline sale authorization has expired.')
  if (!Number.isFinite(Date.parse(sale.payload.occurred_at))) {
    throw new Error('Offline sale occurrence time is invalid.')
  }

  const grant = await loadLatestStoredOfflineAuthorizationGrant(userId, deviceId)
  if (!grant) throw new Error('A valid stored offline authorization grant is required.')
  await verifyOfflineAuthorizationGrant(
    grant,
    trustedKeys,
    { userId, deviceId, now },
  )
  const key = await offlineDb.deviceKeys.get(deviceId)
  if (!key || key.user_id !== userId) throw new Error('The enrolled device signing key is unavailable.')
  if (
    key.public_key_x !== grant.claims.device_public_key_x
    || key.public_key_y !== grant.claims.device_public_key_y
  ) {
    throw new Error('The enrolled device key does not match the signed grant.')
  }

  const payload = canonicalPayload(sale.payload)
  const payloadBytes = new TextEncoder().encode(JSON.stringify(payload))
  const payloadHash = new Uint8Array(await crypto.subtle.digest('SHA-256', payloadBytes))
  const message = new TextEncoder().encode([
    'ARTTECHPOS-OFFLINE-SALE-V1',
    grant.claims.grant_id,
    sale.id,
    encodeBase64Url(payloadHash),
  ].join('\n'))
  const signature = await crypto.subtle.sign(
    { name: 'ECDSA', hash: 'SHA-256' },
    key.private_key,
    message,
  )

  return {
    offline_sale_id: sale.id,
    payload,
    grant: {
      claims: grant.claims,
      signature: grant.signature,
      signed_payload: grant.signed_payload,
    },
    device_signature: encodeBase64Url(new Uint8Array(signature)),
  }
}

function retryDelay(attempt: number, random: () => number): number {
  const base = Math.min(900_000, 2_000 * (2 ** Math.min(Math.max(attempt - 1, 0), 9)))
  return Math.round(base * (0.5 + random()))
}

function isRetryable(error: unknown): boolean {
  if (error instanceof OfflineSyncApiError) {
    return error.status === 408 || error.status === 429 || error.status >= 500
  }
  return error instanceof TypeError
}

function errorMessage(error: unknown): string {
  if (error instanceof OfflineSyncApiError) return error.code
  return error instanceof Error ? error.message : 'offline_sync_failed'
}

export async function syncPendingOfflineSales(
  userId: string,
  deviceId: string,
  options: {
    now?: number
    random?: () => number
    trustedKeys?: Record<string, OfflineGrantTrustedKey>
    send?: (event: unknown) => Promise<OfflineSaleSyncAcknowledgement>
  } = {},
): Promise<OfflineSyncReport> {
  const now = options.now ?? Date.now()
  const random = options.random ?? Math.random
  const trustedKeys = options.trustedKeys ?? loadOfflineGrantTrustedKeys()
  const send = options.send ?? syncOfflineSale
  const report: OfflineSyncReport = { accepted: 0, blocked: 0, retrying: 0, skipped: 0 }
  const pending = await getPendingOutbox(userId, deviceId)

  for (const candidate of pending) {
    const event = await claimOutboxEvent(candidate.id, now)
    if (!event) {
      report.skipped += 1
      continue
    }

    const sale = await offlineDb.offlineSales.get(event.sale_id)
    if (!sale) {
      await markOutboxAttempt(event.id, 'blocked', { error: 'offline_sale_record_missing' })
      report.blocked += 1
      continue
    }

    let signedEvent: Awaited<ReturnType<typeof buildSignedEvent>>
    try {
      signedEvent = await buildSignedEvent(sale, userId, deviceId, now, trustedKeys)
    } catch (error) {
      await markOutboxAttempt(event.id, 'blocked', { error: errorMessage(error) })
      report.blocked += 1
      continue
    }

    let acknowledgement: OfflineSaleSyncAcknowledgement
    try {
      acknowledgement = await send(signedEvent)
    } catch (error) {
      if (isRetryable(error)) {
        const nextAttemptAt = now + retryDelay(event.attempt_count, random)
        await markOutboxAttempt(event.id, 'pending', {
          error: errorMessage(error),
          nextAttemptAt,
        })
        report.retrying += 1
      } else {
        await markOutboxAttempt(event.id, 'blocked', { error: errorMessage(error) })
        report.blocked += 1
      }
      continue
    }

    if (
      acknowledgement.offline_sale_id !== sale.id
      || acknowledgement.accepted !== true
      || !acknowledgement.sale_id
      || !acknowledgement.sale_no
      || !Number.isFinite(Date.parse(acknowledgement.accepted_at))
    ) {
      await markOutboxAttempt(event.id, 'blocked', { error: 'offline_acknowledgement_mismatch' })
      report.blocked += 1
      continue
    }

    await acknowledgeOfflineSale(event.id, {
      sale_id: acknowledgement.sale_id,
      sale_no: acknowledgement.sale_no,
    })
    report.accepted += 1
  }

  return report
}
