import { offlineDb, type OfflineDeviceKey } from './db'

function encodeBase64Url(bytes: Uint8Array): string {
  let binary = ''
  for (const byte of bytes) binary += String.fromCharCode(byte)
  return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/g, '')
}

function decodeBase64Url(value: string): Uint8Array<ArrayBuffer> {
  const normalized = value.replace(/-/g, '+').replace(/_/g, '/') + '='.repeat((4 - value.length % 4) % 4)
  const binary = atob(normalized)
  const bytes = new Uint8Array(new ArrayBuffer(binary.length))
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index)
  }
  return bytes
}

export interface GeneratedOfflineDeviceKey {
  privateKey: CryptoKey
  publicKeyX: string
  publicKeyY: string
}

export async function generateOfflineDeviceKey(): Promise<GeneratedOfflineDeviceKey> {
  if (!globalThis.crypto?.subtle || !globalThis.isSecureContext) {
    throw new Error('A secure browser context (HTTPS or localhost) is required to enroll an offline device.')
  }
  const pair = await crypto.subtle.generateKey(
    { name: 'ECDSA', namedCurve: 'P-256' },
    false,
    ['sign', 'verify'],
  ) as CryptoKeyPair
  const jwk = await crypto.subtle.exportKey('jwk', pair.publicKey)
  if (!jwk.x || !jwk.y || jwk.crv !== 'P-256') {
    throw new Error('The browser did not return a valid P-256 public key.')
  }
  return { privateKey: pair.privateKey, publicKeyX: jwk.x, publicKeyY: jwk.y }
}

export async function saveOfflineDeviceKey(
  deviceId: string,
  userId: string,
  key: GeneratedOfflineDeviceKey,
): Promise<void> {
  const record: OfflineDeviceKey = {
    device_id: deviceId,
    user_id: userId,
    private_key: key.privateKey,
    public_key_x: key.publicKeyX,
    public_key_y: key.publicKeyY,
    created_at: Date.now(),
  }
  await offlineDb.deviceKeys.put(record)
}

export async function signOfflineDeviceChallenge(deviceId: string, nonce: string): Promise<string> {
  const record = await offlineDb.deviceKeys.get(deviceId)
  if (!record) throw new Error('This browser does not hold the enrolled device key.')
  const signature = await crypto.subtle.sign(
    { name: 'ECDSA', hash: 'SHA-256' },
    record.private_key,
    decodeBase64Url(nonce),
  )
  return encodeBase64Url(new Uint8Array(signature))
}
