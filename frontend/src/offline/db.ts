import Dexie, { type Table } from 'dexie'

export interface CachedCatalogueItem<TProduct = unknown> {
  product_unit_id: string
  product_id: string
  user_id: string
  snapshot_id: string
  device_id: string
  captured_at: number
  expires_at: number
  product: TProduct
}

export interface OfflineSalePayload {
  idempotency_key: string
  lines: Array<{ product_unit_id: string; quantity: string }>
  payments: Array<{ method: string; amount: string; amount_received?: string }>
  occurred_at: string
}

export type OfflineSaleStatus = 'queued' | 'syncing' | 'synced' | 'blocked'

export interface OfflineSaleRecord {
  id: string
  user_id: string
  device_id: string
  created_at: number
  expires_at: number
  status: OfflineSaleStatus
  payload: OfflineSalePayload
  server_sale_id?: string
  server_sale_no?: string
  last_error?: string
}

export interface OutboxRecord {
  id: string
  sale_id: string
  user_id: string
  device_id: string
  event_type: 'pos.sale.created'
  created_at: number
  status: 'pending' | 'processing' | 'acknowledged' | 'blocked'
  attempt_count: number
  last_attempt_at?: number
  next_attempt_at?: number
  last_error?: string
}

export interface OfflineDeviceKey {
  device_id: string
  user_id: string
  private_key: CryptoKey
  public_key_x: string
  public_key_y: string
  created_at: number
}

export interface SignedCatalogueSnapshotRecord {
  snapshot_id: string
  user_id: string
  device_id: string
  issued_at: number
  expires_at: number
  signature: string
  signed_payload: string
  claims_json: string
}

export interface OfflineAuthorizationGrantRecord {
  grant_id: string
  user_id: string
  device_id: string
  snapshot_id: string
  issued_at: number
  expires_at: number
  signature: string
  signed_payload: string
}
export interface OfflineMetadata {
  key: string
  value: string | number | boolean
}

class ArttechPosDatabase extends Dexie {
  catalogue!: Table<CachedCatalogueItem, [string, string]>
  offlineSales!: Table<OfflineSaleRecord, string>
  outbox!: Table<OutboxRecord, string>
  metadata!: Table<OfflineMetadata, string>
  deviceKeys!: Table<OfflineDeviceKey, string>
  signedSnapshots!: Table<SignedCatalogueSnapshotRecord, string>
  offlineGrants!: Table<OfflineAuthorizationGrantRecord, string>

  constructor() {
    super('arttechpos-local')
    this.version(1).stores({
      catalogue: 'product_unit_id, product_id, user_id, expires_at',
      offlineSales: 'id, user_id, created_at, status, expires_at',
      outbox: 'id, sale_id, user_id, status, created_at, next_attempt_at, [user_id+status]',
      metadata: 'key',
    })
    this.version(2).stores({
      catalogue: 'product_unit_id, product_id, user_id, expires_at',
      offlineSales: 'id, user_id, created_at, status, expires_at',
      outbox: 'id, sale_id, user_id, status, created_at, next_attempt_at, [user_id+status]',
      metadata: 'key',
      deviceKeys: 'device_id, user_id, created_at',
      signedSnapshots: 'snapshot_id, user_id, device_id, expires_at',
    })
    this.version(3).stores({
      catalogue: '[user_id+product_unit_id], product_id, user_id, expires_at, snapshot_id, device_id',
      offlineSales: 'id, user_id, created_at, status, expires_at',
      outbox: 'id, sale_id, user_id, status, created_at, next_attempt_at, [user_id+status]',
      metadata: 'key',
      deviceKeys: 'device_id, user_id, created_at',
      signedSnapshots: 'snapshot_id, user_id, device_id, expires_at',
    })
    this.version(4).stores({
      catalogue: '[user_id+product_unit_id], product_id, user_id, expires_at, snapshot_id, device_id',
      offlineSales: 'id, user_id, created_at, status, expires_at',
      outbox: 'id, sale_id, user_id, status, created_at, next_attempt_at, [user_id+status]',
      metadata: 'key',
      deviceKeys: 'device_id, user_id, created_at',
      signedSnapshots: 'snapshot_id, user_id, device_id, expires_at',
      offlineGrants: 'grant_id, user_id, device_id, snapshot_id, expires_at',
    })
    this.version(5).stores({
      catalogue: '[user_id+product_unit_id], product_id, user_id, expires_at, snapshot_id, device_id',
      offlineSales: 'id, user_id, device_id, created_at, status, expires_at',
      outbox: 'id, sale_id, user_id, device_id, status, created_at, next_attempt_at, [user_id+device_id+status]',
      metadata: 'key',
      deviceKeys: 'device_id, user_id, created_at',
      signedSnapshots: 'snapshot_id, user_id, device_id, expires_at',
      offlineGrants: 'grant_id, user_id, device_id, snapshot_id, expires_at',
    })
  }
}

export const offlineDb = new ArttechPosDatabase()
export const OFFLINE_DATA_TTL_MS = 24 * 60 * 60 * 1000

export async function loadCachedCatalogue<TProduct>(
  userId: string,
  now = Date.now(),
): Promise<{ products: TProduct[]; capturedAt: number; expiresAt: number } | null> {
  const clockKey = 'catalogue:last-observed-time:' + userId
  const lastObserved = await offlineDb.metadata.get(clockKey)
  if (typeof lastObserved?.value === 'number' && now < lastObserved.value) return null
  await offlineDb.metadata.put({ key: clockKey, value: now })

  const snapshots = await offlineDb.signedSnapshots.where('user_id').equals(userId).toArray()
  const latest = snapshots
    .filter(snapshot => now < snapshot.expires_at)
    .sort((left, right) => right.issued_at - left.issued_at)[0]
  if (!latest) return null

  const rows = await offlineDb.catalogue.where('user_id').equals(userId).toArray()
  const snapshotRows = rows.filter(row => row.snapshot_id === latest.snapshot_id)
  if (!snapshotRows.length) return null
  return {
    products: snapshotRows.map(row => row.product as TProduct),
    capturedAt: latest.issued_at,
    expiresAt: latest.expires_at,
  }
}

export async function queueOfflineSale(
  sale: OfflineSaleRecord,
): Promise<void> {
  const event: OutboxRecord = {
    id: sale.id,
    sale_id: sale.id,
    user_id: sale.user_id,
    device_id: sale.device_id,
    event_type: 'pos.sale.created',
    created_at: sale.created_at,
    status: 'pending',
    attempt_count: 0,
  }
  await offlineDb.transaction('rw', offlineDb.offlineSales, offlineDb.outbox, async () => {
    await offlineDb.offlineSales.add(sale)
    await offlineDb.outbox.add(event)
  })
}

export async function getPendingOutbox(userId: string, deviceId: string): Promise<OutboxRecord[]> {
  return offlineDb.outbox
    .where('[user_id+device_id+status]')
    .anyOf([ [userId, deviceId, 'pending'], [userId, deviceId, 'processing'] ])
    .sortBy('created_at')
}

export async function markOutboxAttempt(
  eventId: string,
  status: OutboxRecord['status'],
  details?: { error?: string; nextAttemptAt?: number },
): Promise<void> {
  await offlineDb.transaction('rw', offlineDb.outbox, offlineDb.offlineSales, async () => {
    const event = await offlineDb.outbox.get(eventId)
    if (!event) return
    await offlineDb.outbox.update(eventId, {
      status,
      attempt_count: event.attempt_count + (status === 'processing' ? 1 : 0),
      last_attempt_at: Date.now(),
      next_attempt_at: details?.nextAttemptAt,
      last_error: details?.error,
    })
    if (status === 'blocked') {
      await offlineDb.offlineSales.update(event.sale_id, { status: 'blocked', last_error: details?.error })
    } else if (status === 'pending') {
      await offlineDb.offlineSales.update(event.sale_id, { status: 'queued', last_error: details?.error })
    } else if (status === 'processing') {
      await offlineDb.offlineSales.update(event.sale_id, { status: 'syncing', last_error: undefined })
    }
  })
}


export async function storeSignedCatalogueSnapshot(snapshot: {
  claims: {
    snapshot_id: string
    user_id: string
    device_id: string
    issued_at: string
    expires_at: string
    catalogue: Array<{ product_id: string; product_unit_id: string }>
  }
  signature: string
  signed_payload: string
}): Promise<void> {
  const { claims } = snapshot
  const capturedAt = Date.parse(claims.issued_at)
  const expiresAt = Date.parse(claims.expires_at)
  if (!Number.isFinite(capturedAt) || !Number.isFinite(expiresAt) || expiresAt <= capturedAt) {
    throw new Error('The server snapshot has invalid timestamps.')
  }
  await offlineDb.transaction('rw', offlineDb.catalogue, offlineDb.signedSnapshots, offlineDb.metadata, async () => {
    await offlineDb.catalogue.where('user_id').equals(claims.user_id).delete()
    await offlineDb.catalogue.bulkPut(claims.catalogue.map(product => ({
      product_unit_id: product.product_unit_id,
      product_id: product.product_id,
      user_id: claims.user_id,
      snapshot_id: claims.snapshot_id,
      device_id: claims.device_id,
      captured_at: capturedAt,
      expires_at: expiresAt,
      product,
    })))
    await offlineDb.signedSnapshots.put({
      snapshot_id: claims.snapshot_id,
      user_id: claims.user_id,
      device_id: claims.device_id,
      issued_at: capturedAt,
      expires_at: expiresAt,
      signature: snapshot.signature,
      signed_payload: snapshot.signed_payload,
      claims_json: JSON.stringify(claims),
    })
    await offlineDb.metadata.put({ key: 'catalogue:last-successful-refresh', value: capturedAt })
  })
}


export async function claimOutboxEvent(
  eventId: string,
  now = Date.now(),
): Promise<OutboxRecord | null> {
  return offlineDb.transaction('rw', offlineDb.outbox, offlineDb.offlineSales, async () => {
    const event = await offlineDb.outbox.get(eventId)
    if (!event || event.status === 'acknowledged' || event.status === 'blocked') return null
    if (event.next_attempt_at !== undefined && event.next_attempt_at > now) return null
    if (event.status === 'processing' && event.last_attempt_at !== undefined && now - event.last_attempt_at < 120_000) {
      return null
    }
    const sale = await offlineDb.offlineSales.get(event.sale_id)
    if (!sale || sale.status === 'synced' || sale.status === 'blocked') return null
    const claimed: OutboxRecord = {
      ...event,
      status: 'processing',
      attempt_count: event.attempt_count + 1,
      last_attempt_at: now,
      next_attempt_at: undefined,
      last_error: undefined,
    }
    await offlineDb.outbox.put(claimed)
    await offlineDb.offlineSales.update(event.sale_id, { status: 'syncing', last_error: undefined })
    return claimed
  })
}

export async function acknowledgeOfflineSale(
  eventId: string,
  acknowledgement: { sale_id: string; sale_no: string },
): Promise<void> {
  await offlineDb.transaction('rw', offlineDb.outbox, offlineDb.offlineSales, async () => {
    const event = await offlineDb.outbox.get(eventId)
    if (!event) throw new Error('The offline outbox event no longer exists.')
    await offlineDb.outbox.update(eventId, {
      status: 'acknowledged',
      last_attempt_at: Date.now(),
      next_attempt_at: undefined,
      last_error: undefined,
    })
    await offlineDb.offlineSales.update(event.sale_id, {
      status: 'synced',
      server_sale_id: acknowledgement.sale_id,
      server_sale_no: acknowledgement.sale_no,
      last_error: undefined,
    })
  })
}
