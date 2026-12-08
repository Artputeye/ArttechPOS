import {
  finishOfflinePasskeyRegistration,
  startOfflinePasskeyRegistration,
  createOfflineChallenge,
  type OfflinePasskeyRegistrationOptions,
} from '../features/offline/api'
import { signOfflineDeviceChallenge } from './device'

function decodeBase64Url(value: string): Uint8Array<ArrayBuffer> {
  const normalized = value.replace(/-/g, '+').replace(/_/g, '/') + '='.repeat((4 - value.length % 4) % 4)
  const binary = atob(normalized)
  const bytes = new Uint8Array(new ArrayBuffer(binary.length))
  for (let index = 0; index < binary.length; index += 1) bytes[index] = binary.charCodeAt(index)
  return bytes
}

function encodeBase64Url(value: ArrayBuffer): string {
  const bytes = new Uint8Array(value)
  let binary = ''
  for (const byte of bytes) binary += String.fromCharCode(byte)
  return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/g, '')
}

function browserCreationOptions(options: OfflinePasskeyRegistrationOptions['publicKey']): PublicKeyCredentialCreationOptions {
  return {
    ...options,
    challenge: decodeBase64Url(options.challenge),
    user: { ...options.user, id: decodeBase64Url(options.user.id) },
    excludeCredentials: options.excludeCredentials?.map(item => ({
      ...item,
      id: decodeBase64Url(item.id),
    })),
  } as PublicKeyCredentialCreationOptions
}

export async function registerOfflinePasskey(token: string, deviceId: string, currentPassword: string): Promise<void> {
  if (!globalThis.isSecureContext || !navigator.credentials?.create || !globalThis.PublicKeyCredential) {
    throw new Error('A supported WebAuthn browser in a secure context is required.')
  }

  const deviceChallenge = await createOfflineChallenge(token, deviceId)
  const deviceSignature = await signOfflineDeviceChallenge(deviceId, deviceChallenge.nonce)
  const started = await startOfflinePasskeyRegistration(token, deviceId, currentPassword, deviceChallenge.challenge_id, deviceSignature)
  const credential = await navigator.credentials.create({
    publicKey: browserCreationOptions(started.options.publicKey),
  })
  if (!(credential instanceof PublicKeyCredential) || !(credential.response instanceof AuthenticatorAttestationResponse)) {
    throw new Error('The authenticator did not return a valid passkey registration response.')
  }

  const response = credential.response
  await finishOfflinePasskeyRegistration(token, deviceId, {
    ceremony_id: started.ceremony_id,
    credential: {
      id: credential.id,
      rawId: encodeBase64Url(credential.rawId),
      type: credential.type,
      response: {
        attestationObject: encodeBase64Url(response.attestationObject),
        clientDataJSON: encodeBase64Url(response.clientDataJSON),
        transports: response.getTransports?.() ?? [],
      },
      extensions: credential.getClientExtensionResults(),
    },
  })
}
