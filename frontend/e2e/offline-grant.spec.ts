import { expect, test } from '@playwright/test'

test('browser verifies signed offline grants and binds them to the stored snapshot', async ({ page }) => {
  await page.goto('/')
  const result = await page.evaluate(async () => {
    const dbModuleUrl = new URL('/src/offline/db.ts', location.origin).href
    const { offlineDb } = await import(/* @vite-ignore */ dbModuleUrl)
    const grantModuleUrl = new URL('/src/offline/grant.ts', location.origin).href
    const { verifyOfflineAuthorizationGrant } = await import(/* @vite-ignore */ grantModuleUrl)
    const pair = await crypto.subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, true, ['sign', 'verify']) as CryptoKeyPair
    const jwk = await crypto.subtle.exportKey('jwk', pair.publicKey)
    const b64 = (bytes: Uint8Array) => {
      let raw = ''
      for (const byte of bytes) raw += String.fromCharCode(byte)
      return btoa(raw).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/g, '')
    }
    const now = Date.now()
    const userId = '10000000-0000-4000-8000-000000000001'
    const deviceId = '20000000-0000-4000-8000-000000000002'
    const snapshotId = '30000000-0000-4000-8000-000000000003'
    const snapshotBytes = new TextEncoder().encode('signed catalogue snapshot test bytes')
    const snapshotHash = new Uint8Array(await crypto.subtle.digest('SHA-256', snapshotBytes))
    await offlineDb.signedSnapshots.put({
      snapshot_id: snapshotId, user_id: userId, device_id: deviceId,
      issued_at: now, expires_at: now + 24 * 60 * 60 * 1000,
      signature: 'fixture', signed_payload: b64(snapshotBytes), claims_json: '{}',
    })
    const claims = {
      version: 1, grant_id: '40000000-0000-4000-8000-000000000004',
      key_id: 'browser-test-key', user_id: userId, device_id: deviceId,
      device_public_key_x: jwk.x!, device_public_key_y: jwk.y!,
      passkey_id: '50000000-0000-4000-8000-000000000005',
      credential_id: b64(new Uint8Array([1, 2, 3, 4])),
      passkey_public_key_x: jwk.x!, passkey_public_key_y: jwk.y!,
      rp_id: 'localhost', origin: location.origin,
      snapshot_id: snapshotId, snapshot_payload_hash: b64(snapshotHash),
      issued_at: new Date(now).toISOString(), expires_at: new Date(now + 60 * 60 * 1000).toISOString(),
      scopes: ['offline.sales.create'],
    }
    const payload = new TextEncoder().encode(JSON.stringify(claims))
    const signature = new Uint8Array(await crypto.subtle.sign({ name: 'ECDSA', hash: 'SHA-256' }, pair.privateKey, payload))
    const grant = { claims, signed_payload: b64(payload), signature: b64(signature) }
    const keys = { 'browser-test-key': { x: jwk.x!, y: jwk.y! } }
    const context = { userId, deviceId, now }
    await verifyOfflineAuthorizationGrant(grant, keys, context)
    const signVariant = async (overrides: Partial<typeof claims>) => {
      const variantClaims = { ...claims, ...overrides }
      const variantPayload = new TextEncoder().encode(JSON.stringify(variantClaims))
      const variantSignature = new Uint8Array(await crypto.subtle.sign({ name: 'ECDSA', hash: 'SHA-256' }, pair.privateKey, variantPayload))
      return { claims: variantClaims, signed_payload: b64(variantPayload), signature: b64(variantSignature) }
    }
    const rejects = async (candidate: typeof grant) => {
      try { await verifyOfflineAuthorizationGrant(candidate, keys, context); return false }
      catch { return true }
    }
    const expiredRejected = await rejects(await signVariant({ expires_at: new Date(now - 1000).toISOString() }))
    const wrongOriginRejected = await rejects(await signVariant({ origin: 'https://attacker.invalid' }))
    const wrongRpIdRejected = await rejects(await signVariant({ rp_id: 'attacker.invalid' }))
    const wrongScopeRejected = await rejects(await signVariant({ scopes: ['offline.admin'] }))
    const wrongUserRejected = await rejects(await signVariant({ user_id: '90000000-0000-4000-8000-000000000009' }))
    let claimsTamperRejected = false
    try { await verifyOfflineAuthorizationGrant({ ...grant, claims: { ...claims, scopes: ['offline.admin'] } }, keys, context) }
    catch { claimsTamperRejected = true }
    await offlineDb.signedSnapshots.update(snapshotId, { signed_payload: b64(new TextEncoder().encode('tampered snapshot')) })
    let snapshotTamperRejected = false
    try { await verifyOfflineAuthorizationGrant(grant, keys, context) }
    catch { snapshotTamperRejected = true }
    await offlineDb.signedSnapshots.delete(snapshotId)
    return { claimsTamperRejected, snapshotTamperRejected, expiredRejected, wrongOriginRejected, wrongRpIdRejected, wrongScopeRejected, wrongUserRejected }
  })
  expect(result.claimsTamperRejected).toBe(true)
  expect(result.snapshotTamperRejected).toBe(true)
  expect(result.expiredRejected).toBe(true)
  expect(result.wrongOriginRejected).toBe(true)
  expect(result.wrongRpIdRejected).toBe(true)
  expect(result.wrongScopeRejected).toBe(true)
  expect(result.wrongUserRejected).toBe(true)
})

test('virtual authenticator unlock verifies a fresh user-verified WebAuthn assertion', async ({ page }) => {
  await page.goto('http://localhost:4173/')
  const cdp = await page.context().newCDPSession(page)
  await cdp.send('WebAuthn.enable')
  const { authenticatorId } = await cdp.send('WebAuthn.addVirtualAuthenticator', {
    options: { protocol: 'ctap2', transport: 'internal', hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true },
  })
  try {
    const setup = await page.evaluate(async () => {
      const dbUrl = new URL('/src/offline/db.ts', location.origin).href
      const { offlineDb } = await import(/* @vite-ignore */ dbUrl)
      const b64u = (bytes: Uint8Array) => {
        let raw = ''; for (const byte of bytes) raw += String.fromCharCode(byte)
        return btoa(raw).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/g, '')
      }
      const b64 = (bytes: Uint8Array) => {
        let raw = ''; for (const byte of bytes) raw += String.fromCharCode(byte)
        return btoa(raw)
      }
      const userId = '11000000-0000-4000-8000-000000000001'
      const deviceId = '22000000-0000-4000-8000-000000000002'
      const snapshotId = '33000000-0000-4000-8000-000000000003'
      const now = Date.now()
      const signer = await crypto.subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, true, ['sign', 'verify']) as CryptoKeyPair
      const signerJwk = await crypto.subtle.exportKey('jwk', signer.publicKey)
      const passkey = await crypto.subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, true, ['sign', 'verify']) as CryptoKeyPair
      const passkeyJwk = await crypto.subtle.exportKey('jwk', passkey.publicKey)
      const device = await crypto.subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, false, ['sign', 'verify']) as CryptoKeyPair
      const deviceJwk = await crypto.subtle.exportKey('jwk', device.publicKey)
      const credentialId = crypto.getRandomValues(new Uint8Array(new ArrayBuffer(32)))
      const userHandle = crypto.getRandomValues(new Uint8Array(new ArrayBuffer(32)))
      const privateKey = new Uint8Array(await crypto.subtle.exportKey('pkcs8', passkey.privateKey))
      await offlineDb.deviceKeys.put({
        device_id: deviceId, user_id: userId, private_key: device.privateKey,
        public_key_x: deviceJwk.x!, public_key_y: deviceJwk.y!, created_at: now,
      })
      const snapshotBytes = new TextEncoder().encode('virtual authenticator signed snapshot')
      const snapshotHash = new Uint8Array(await crypto.subtle.digest('SHA-256', snapshotBytes))
      await offlineDb.signedSnapshots.put({
        snapshot_id: snapshotId, user_id: userId, device_id: deviceId, issued_at: now,
        expires_at: now + 86400000, signature: 'fixture', signed_payload: b64u(snapshotBytes), claims_json: '{}',
      })
      const claims = {
        version: 1, grant_id: '44000000-0000-4000-8000-000000000004', key_id: 'virtual-test-key',
        user_id: userId, device_id: deviceId, device_public_key_x: deviceJwk.x!, device_public_key_y: deviceJwk.y!,
        passkey_id: '55000000-0000-4000-8000-000000000005', credential_id: b64u(credentialId),
        passkey_public_key_x: passkeyJwk.x!, passkey_public_key_y: passkeyJwk.y!,
        rp_id: 'localhost', origin: location.origin, snapshot_id: snapshotId,
        snapshot_payload_hash: b64u(snapshotHash), issued_at: new Date(now).toISOString(),
        expires_at: new Date(now + 3600000).toISOString(), scopes: ['offline.sales.create'],
      }
      const payload = new TextEncoder().encode(JSON.stringify(claims))
      const signature = new Uint8Array(await crypto.subtle.sign({ name: 'ECDSA', hash: 'SHA-256' }, signer.privateKey, payload))
      return {
        userId, deviceId, credentialId: b64(credentialId), userHandle: b64(userHandle), privateKey: b64(privateKey),
        grant: { claims, signature: b64u(signature), signed_payload: b64u(payload) },
        keys: { 'virtual-test-key': { x: signerJwk.x!, y: signerJwk.y! } },
      }
    })
    await cdp.send('WebAuthn.addCredential', {
      authenticatorId, credential: {
        credentialId: setup.credentialId, isResidentCredential: true,
        rpId: 'localhost', privateKey: setup.privateKey, userHandle: setup.userHandle, signCount: 0,
      },
    })
    await page.evaluate(async ({ grant, keys, userId, deviceId }) => {
      const grantUrl = new URL('/src/offline/grant.ts', location.origin).href
      const { unlockOfflineAuthorizationGrant } = await import(/* @vite-ignore */ grantUrl)
      const button = document.createElement('button')
      button.id = 'run-offline-unlock'
      button.textContent = 'Unlock offline'
      button.addEventListener('click', async () => {
        try {
          const value = await unlockOfflineAuthorizationGrant(grant, keys, { userId, deviceId })
          Object.assign(window, { __offlineUnlockResult: value })
        } catch (error) {
          Object.assign(window, { __offlineUnlockError: error instanceof Error ? error.message : String(error) })
        }
      })
      document.body.append(button)
    }, { grant: setup.grant, keys: setup.keys, userId: setup.userId, deviceId: setup.deviceId })
    await page.click('#run-offline-unlock')
    await expect.poll(() => page.evaluate(() => { const state = window as Window & { __offlineUnlockResult?: unknown; __offlineUnlockError?: unknown }; return Boolean(state.__offlineUnlockResult || state.__offlineUnlockError) })).toBe(true)
    const failure = await page.evaluate(() => (window as Window & { __offlineUnlockError?: string }).__offlineUnlockError)
    expect(failure).toBeUndefined()
    const result = await page.evaluate(() => (window as Window & { __offlineUnlockResult?: { scopes: string[] } }).__offlineUnlockResult)
    expect(result?.scopes).toEqual(['offline.sales.create'])
  } finally {
    await cdp.send('WebAuthn.removeVirtualAuthenticator', { authenticatorId })
    await cdp.detach()
  }
})


test('WebAuthn assertion verifier rejects missing UV, altered challenge/signature and wrong credential', async ({ page }) => {
  await page.goto('/')
  const result = await page.evaluate(async () => {
    const moduleUrl = new URL('/src/offline/grant.ts', location.origin).href
    const { verifyOfflineWebAuthnAssertion } = await import(/* @vite-ignore */ moduleUrl)
    const pair = await crypto.subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, true, ['sign', 'verify']) as CryptoKeyPair
    const jwk = await crypto.subtle.exportKey('jwk', pair.publicKey)
    const challenge = 'dGVzdC1jaGFsbGVuZ2UtMzItdGVzdA'
    const credentialId = 'AQIDBAUGBwgJCgsMDQ4PEA'
    const rpId = 'localhost'
    const origin = location.origin
    const rpHash = new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(rpId)))
    const clientDataJSON = new TextEncoder().encode(JSON.stringify({ type: 'webauthn.get', challenge, origin, crossOrigin: false }))
    const authenticatorData = new Uint8Array(37)
    authenticatorData.set(rpHash)
    authenticatorData[32] = 0x05
    const signedBytes = async (cd: Uint8Array, ad: Uint8Array) => {
      const cdBuffer = cd.buffer.slice(cd.byteOffset, cd.byteOffset + cd.byteLength) as ArrayBuffer
      const hash = new Uint8Array(await crypto.subtle.digest('SHA-256', cdBuffer))
      const value = new Uint8Array(ad.length + hash.length)
      value.set(ad); value.set(hash, ad.length)
      return value
    }
    const signature = new Uint8Array(await crypto.subtle.sign({ name: 'ECDSA', hash: 'SHA-256' }, pair.privateKey, await signedBytes(clientDataJSON, authenticatorData)))
    const base = {
      credentialId, expectedCredentialId: credentialId, clientDataJSON, authenticatorData, signature,
      challenge, origin, rpId, publicKeyX: jwk.x!, publicKeyY: jwk.y!,
    }
    const rejects = async (input: typeof base) => {
      try { await verifyOfflineWebAuthnAssertion(input); return false }
      catch { return true }
    }
    const noUvData = new Uint8Array(authenticatorData); noUvData[32] = 0x01
    const noUvSignature = new Uint8Array(await crypto.subtle.sign({ name: 'ECDSA', hash: 'SHA-256' }, pair.privateKey, await signedBytes(clientDataJSON, noUvData)))
    const wrongChallengeData = new TextEncoder().encode(JSON.stringify({ type: 'webauthn.get', challenge: 'wrong-challenge', origin, crossOrigin: false }))
    const wrongChallengeSignature = new Uint8Array(await crypto.subtle.sign({ name: 'ECDSA', hash: 'SHA-256' }, pair.privateKey, await signedBytes(wrongChallengeData, authenticatorData)))
    const wrongOriginData = new TextEncoder().encode(JSON.stringify({ type: 'webauthn.get', challenge, origin: 'https://attacker.invalid', crossOrigin: false }))
    const wrongOriginSignature = new Uint8Array(await crypto.subtle.sign({ name: 'ECDSA', hash: 'SHA-256' }, pair.privateKey, await signedBytes(wrongOriginData, authenticatorData)))
    const crossOriginData = new TextEncoder().encode(JSON.stringify({ type: 'webauthn.get', challenge, origin, crossOrigin: true }))
    const crossOriginSignature = new Uint8Array(await crypto.subtle.sign({ name: 'ECDSA', hash: 'SHA-256' }, pair.privateKey, await signedBytes(crossOriginData, authenticatorData)))
    const wrongSignature = new Uint8Array(signature); wrongSignature[wrongSignature.length - 1] ^= 0x01
    return {
      validAccepted: !(await rejects(base)),
      missingUvRejected: await rejects({ ...base, authenticatorData: noUvData, signature: noUvSignature }),
      alteredChallengeRejected: await rejects({ ...base, clientDataJSON: wrongChallengeData, signature: wrongChallengeSignature }),
      wrongOriginRejected: await rejects({ ...base, clientDataJSON: wrongOriginData, signature: wrongOriginSignature }),
      crossOriginRejected: await rejects({ ...base, clientDataJSON: crossOriginData, signature: crossOriginSignature }),
      wrongRpIdRejected: await rejects({ ...base, rpId: 'attacker.invalid' }),
      alteredSignatureRejected: await rejects({ ...base, signature: wrongSignature }),
      wrongCredentialRejected: await rejects({ ...base, credentialId: 'ZmFrZS1jcmVkZW50aWFs' }),
    }
  })
  expect(result.validAccepted).toBe(true)
  expect(result.missingUvRejected).toBe(true)
  expect(result.alteredChallengeRejected).toBe(true)
  expect(result.wrongOriginRejected).toBe(true)
  expect(result.crossOriginRejected).toBe(true)
  expect(result.wrongRpIdRejected).toBe(true)
  expect(result.alteredSignatureRejected).toBe(true)
  expect(result.wrongCredentialRejected).toBe(true)
})


test('offline sync retries transient failures and marks a sale synced only after a matching acknowledgement', async ({ page }) => {
  await page.goto('/')
  let capturedEvent: Record<string, unknown> | undefined
  let authorizationHeader = ''
  await page.route('**/api/v1/sync/sales', async route => {
    const request = route.request()
    capturedEvent = request.postDataJSON() as Record<string, unknown>
    authorizationHeader = request.headers().authorization ?? ''
    const offlineSaleId = String(capturedEvent.offline_sale_id)
    await route.fulfill({
      status: 201,
      contentType: 'application/json',
      body: JSON.stringify({
        offline_sale_id: offlineSaleId,
        accepted: true,
        idempotent_replay: false,
        sale_id: '66000000-0000-4000-8000-000000000006',
        sale_no: 'S-OFFLINE-E2E',
        accepted_at: new Date().toISOString(),
      }),
    })
  })

  const result = await page.evaluate(async () => {
    const dbUrl = new URL('/src/offline/db.ts', location.origin).href
    const { offlineDb, queueOfflineSale } = await import(/* @vite-ignore */ dbUrl)
    const syncUrl = new URL('/src/offline/sync.ts', location.origin).href
    const { syncPendingOfflineSales } = await import(/* @vite-ignore */ syncUrl)
    const apiUrl = new URL('/src/features/offline/api.ts', location.origin).href
    const { OfflineSyncApiError } = await import(/* @vite-ignore */ apiUrl)

    const b64u = (bytes: Uint8Array) => {
      let raw = ''
      for (const byte of bytes) raw += String.fromCharCode(byte)
      return btoa(raw).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/g, '')
    }
    const now = Date.now()
    const userId = '71000000-0000-4000-8000-000000000001'
    const deviceId = '72000000-0000-4000-8000-000000000002'
    const saleId = '73000000-0000-4000-8000-000000000003'
    const snapshotId = '74000000-0000-4000-8000-000000000004'
    const devicePair = await crypto.subtle.generateKey(
      { name: 'ECDSA', namedCurve: 'P-256' }, false, ['sign', 'verify'],
    ) as CryptoKeyPair
    const deviceJwk = await crypto.subtle.exportKey('jwk', devicePair.publicKey)
    const grantPair = await crypto.subtle.generateKey(
      { name: 'ECDSA', namedCurve: 'P-256' }, true, ['sign', 'verify'],
    ) as CryptoKeyPair
    const grantJwk = await crypto.subtle.exportKey('jwk', grantPair.publicKey)
    const snapshotBytes = new TextEncoder().encode('offline sync snapshot fixture')
    const snapshotHash = new Uint8Array(await crypto.subtle.digest('SHA-256', snapshotBytes))
    const issuedAt = new Date(now - 1000).toISOString()
    const expiresAt = new Date(now + 60 * 60 * 1000).toISOString()

    await offlineDb.deviceKeys.put({
      device_id: deviceId,
      user_id: userId,
      private_key: devicePair.privateKey,
      public_key_x: deviceJwk.x!,
      public_key_y: deviceJwk.y!,
      created_at: now,
    })
    await offlineDb.signedSnapshots.put({
      snapshot_id: snapshotId,
      user_id: userId,
      device_id: deviceId,
      issued_at: now - 1000,
      expires_at: now + 24 * 60 * 60 * 1000,
      signature: 'test-snapshot-signature',
      signed_payload: b64u(snapshotBytes),
      claims_json: '{}',
    })
    const claims = {
      version: 1,
      grant_id: '75000000-0000-4000-8000-000000000005',
      key_id: 'offline-sync-test-key',
      user_id: userId,
      device_id: deviceId,
      device_public_key_x: deviceJwk.x!,
      device_public_key_y: deviceJwk.y!,
      passkey_id: '76000000-0000-4000-8000-000000000006',
      credential_id: b64u(new Uint8Array([1, 2, 3, 4])),
      passkey_public_key_x: grantJwk.x!,
      passkey_public_key_y: grantJwk.y!,
      rp_id: 'localhost',
      origin: location.origin,
      snapshot_id: snapshotId,
      snapshot_payload_hash: b64u(snapshotHash),
      issued_at: issuedAt,
      expires_at: expiresAt,
      scopes: ['offline.sales.create'],
    }
    const grantPayload = new TextEncoder().encode(JSON.stringify(claims))
    const grantSignature = new Uint8Array(await crypto.subtle.sign(
      { name: 'ECDSA', hash: 'SHA-256' }, grantPair.privateKey, grantPayload,
    ))
    const grantEnvelope = {
      claims,
      signature: b64u(grantSignature),
      signed_payload: b64u(grantPayload),
    }
    await offlineDb.offlineGrants.put({
      grant_id: claims.grant_id,
      user_id: userId,
      device_id: deviceId,
      snapshot_id: snapshotId,
      issued_at: now - 1000,
      expires_at: now + 60 * 60 * 1000,
      signature: grantEnvelope.signature,
      signed_payload: grantEnvelope.signed_payload,
    })

    await queueOfflineSale({
      id: saleId,
      user_id: userId,
      device_id: deviceId,
      created_at: now,
      expires_at: now + 60 * 60 * 1000,
      status: 'queued',
      payload: {
        idempotency_key: saleId,
        lines: [{ product_unit_id: '77000000-0000-4000-8000-000000000007', quantity: '1' }],
        payments: [{ method: 'cash', amount: '65', amount_received: '100' }],
        occurred_at: new Date(now).toISOString(),
      },
    })

    const trustedKeys = { [claims.key_id]: { x: grantJwk.x!, y: grantJwk.y! } }
    const first = await syncPendingOfflineSales(userId, deviceId, {
      now,
      random: () => 0.5,
      trustedKeys,
      send: async () => { throw new OfflineSyncApiError('temporary server error', 503, 'server_busy') },
    })
    const afterRetry = await offlineDb.offlineSales.get(saleId)
    const outboxAfterRetry = await offlineDb.outbox.get(saleId)

    const second = await syncPendingOfflineSales(userId, deviceId, {
      now: now + 3000,
      random: () => 0.5,
      trustedKeys,
    })
    const syncedSale = await offlineDb.offlineSales.get(saleId)
    const acknowledgedEvent = await offlineDb.outbox.get(saleId)
    await offlineDb.offlineSales.delete(saleId)
    await offlineDb.outbox.delete(saleId)
    await offlineDb.signedSnapshots.delete(snapshotId)
    await offlineDb.offlineGrants.delete(claims.grant_id)

    return {
      userId, deviceId, saleId,
      first,
      afterRetryStatus: afterRetry?.status,
      retryOutboxStatus: outboxAfterRetry?.status,
      retryAt: outboxAfterRetry?.next_attempt_at,
      second,
      syncedStatus: syncedSale?.status,
      serverSaleNo: syncedSale?.server_sale_no,
      outboxStatus: acknowledgedEvent?.status,
    }
  })

  expect(result.first.retrying).toBe(1)
  expect(result.afterRetryStatus).toBe('queued')
  expect(result.retryOutboxStatus).toBe('pending')
  expect(result.retryAt).toBeGreaterThan(0)
  expect(result.second.accepted).toBe(1)
  expect(result.syncedStatus).toBe('synced')
  expect(result.serverSaleNo).toBe('S-OFFLINE-E2E')
  expect(result.outboxStatus).toBe('acknowledged')
  expect(capturedEvent?.offline_sale_id).toBe(result.saleId)
  expect(authorizationHeader).toBe('')
  const grant = capturedEvent?.grant as { claims?: { grant_id?: string }; signature?: string }
  expect(grant.claims?.grant_id).toBeTruthy()
  expect(typeof capturedEvent?.device_signature).toBe('string')
  expect(String(capturedEvent?.device_signature).length).toBe(86)
  const signatureValid = await page.evaluate(async ({ deviceId, event }) => {
    const dbUrl = new URL('/src/offline/db.ts', location.origin).href
    const { offlineDb } = await import(/* @vite-ignore */ dbUrl)
    const key = await offlineDb.deviceKeys.get(deviceId)
    if (!key) return false
    const b64u = (value: string) => {
      const normalized = value.replace(/-/g, '+').replace(/_/g, '/') + '='.repeat((4 - value.length % 4) % 4)
      const raw = atob(normalized)
      const bytes = new Uint8Array(new ArrayBuffer(raw.length))
      for (let index = 0; index < raw.length; index += 1) bytes[index] = raw.charCodeAt(index)
      return bytes
    }
    const payloadBytes = new TextEncoder().encode(JSON.stringify(event.payload))
    const hash = new Uint8Array(await crypto.subtle.digest('SHA-256', payloadBytes))
    const hashText = (() => {
      let raw = ''
      for (const byte of hash) raw += String.fromCharCode(byte)
      return btoa(raw).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/g, '')
    })()
    const grant = event.grant as { claims: { grant_id: string } }
    const message = new TextEncoder().encode([
      'ARTTECHPOS-OFFLINE-SALE-V1',
      grant.claims.grant_id,
      String(event.offline_sale_id),
      hashText,
    ].join('\n'))
    const publicKey = await crypto.subtle.importKey(
      'jwk',
      { kty: 'EC', crv: 'P-256', x: key.public_key_x, y: key.public_key_y, ext: true, key_ops: ['verify'] },
      { name: 'ECDSA', namedCurve: 'P-256' },
      false,
      ['verify'],
    )
    const valid = await crypto.subtle.verify(
      { name: 'ECDSA', hash: 'SHA-256' },
      publicKey,
      b64u(String(event.device_signature)),
      message,
    )
    await offlineDb.deviceKeys.delete(deviceId)
    return valid
  }, { deviceId: result.deviceId, event: capturedEvent! })
  expect(signatureValid).toBe(true)
})
