import type { OfflineAuthorizationGrant } from '../features/offline/api'
import { offlineDb, type OfflineAuthorizationGrantRecord } from './db'
export interface OfflineGrantTrustedKey { x: string; y: string }
export interface OfflineGrantContext { userId: string; deviceId: string; now?: number }
export interface OfflineUnlockResult { grantId: string; userId: string; deviceId: string; unlockedAt: number; scopes: string[] }
function dec(v: string): Uint8Array<ArrayBuffer> {
 if (!/^[A-Za-z0-9_-]+$/.test(v)) throw new Error('Invalid base64url.')
 const s=v.replace(/-/g,'+').replace(/_/g,'/')+'='.repeat((4-v.length%4)%4), b=atob(s), a=new Uint8Array(new ArrayBuffer(b.length))
 for(let i=0;i<b.length;i++) a[i]=b.charCodeAt(i); return a
}
function enc(a: Uint8Array): string { let b=''; for(const x of a)b+=String.fromCharCode(x); return btoa(b).split('+').join('-').split('/').join('_').replace(/=+$/g,'') }
function eq(a: Uint8Array,b: Uint8Array): boolean { if(a.length!==b.length)return false;let d=0;for(let i=0;i<a.length;i++)d|=a[i]^b[i];return d===0 }
function derRaw(a: Uint8Array): Uint8Array<ArrayBuffer> {
 if(a.length===64)return new Uint8Array(a)
 if(a.length<8||a[0]!==48)throw new Error('Invalid authenticator ECDSA signature.')
 let p=2;if(a[1]&128){const n=a[1]&127;if(n<1||n>2)throw new Error('Invalid DER length.');p+=n}
 if(a[p]!==2)throw new Error('Invalid ECDSA R.')
 const rl=a[p+1],r=a.slice(p+2,p+2+rl),q=p+2+rl
 if(a[q]!==2)throw new Error('Invalid ECDSA S.')
 const sl=a[q+1],s=a.slice(q+2,q+2+sl),trim=(v:Uint8Array)=>v.length>32&&v[0]===0?v.slice(1):v,rr=trim(r),ss=trim(s)
 if(rr.length>32||ss.length>32||q+2+sl>a.length)throw new Error('Invalid ECDSA component.')
 const out=new Uint8Array(new ArrayBuffer(64));out.set(rr,32-rr.length);out.set(ss,64-ss.length);return out
}
function validate(g:OfflineAuthorizationGrant,c:OfflineGrantContext):void {
 const x=g.claims,n=c.now??Date.now(),i=Date.parse(x.issued_at),e=Date.parse(x.expires_at)
 if(x.version!==1||x.user_id!==c.userId||x.device_id!==c.deviceId)throw new Error('Grant user/device binding mismatch.')
 if(!x.grant_id||!x.snapshot_id||!x.passkey_id||!x.key_id)throw new Error('Grant identifiers missing.')
 if(x.scopes.length!==1||x.scopes[0]!=='offline.sales.create')throw new Error('Unsupported offline grant scope.')
 if(!Number.isFinite(i)||!Number.isFinite(e)||i>n+60000||e<=n||e<=i||e-i>43200000)throw new Error('Grant expired or lifetime invalid.')
 if(!x.rp_id||!x.origin||!x.credential_id||dec(x.device_public_key_x).length!==32||dec(x.device_public_key_y).length!==32||dec(x.passkey_public_key_x).length!==32||dec(x.passkey_public_key_y).length!==32||dec(x.snapshot_payload_hash).length!==32)throw new Error('Invalid grant key material.')
 if(typeof location!=='undefined'){
  if(x.origin!==location.origin)throw new Error('Grant origin does not match this browser origin.')
  const host=location.hostname.toLowerCase(),rp=x.rp_id.toLowerCase()
  if(host!==rp&&!host.endsWith('.'+rp))throw new Error('Grant RP ID is not valid for this browser origin.')
 }
}
async function snapshotBound(g:OfflineAuthorizationGrant,c:OfflineGrantContext):Promise<void>{
 const r=await offlineDb.signedSnapshots.get(g.claims.snapshot_id)
 if(!r||r.user_id!==c.userId||r.device_id!==c.deviceId)throw new Error('Signed catalogue snapshot missing or bound to another device.')
 const n=c.now??Date.now();if(r.expires_at<=n||r.expires_at<Date.parse(g.claims.expires_at))throw new Error('Grant outlives its catalogue snapshot.')
 const h=new Uint8Array(await crypto.subtle.digest('SHA-256',dec(r.signed_payload)))
 if(!eq(h,dec(g.claims.snapshot_payload_hash)))throw new Error('Grant is not bound to the stored snapshot.')
}
export async function verifyOfflineAuthorizationGrant(g:OfflineAuthorizationGrant,keys:Record<string,OfflineGrantTrustedKey>,c:OfflineGrantContext):Promise<void>{
 validate(g,c);const t=keys[g.claims.key_id];if(!t)throw new Error('Offline grant signing key is not trusted.')
 const p=dec(g.signed_payload),parsed=JSON.parse(new TextDecoder().decode(p)) as OfflineAuthorizationGrant['claims']
 if(JSON.stringify(parsed)!==JSON.stringify(g.claims))throw new Error('Grant claims differ from signed bytes.')
 const k=await crypto.subtle.importKey('jwk',{kty:'EC',crv:'P-256',x:t.x,y:t.y,ext:true,key_ops:['verify']},{name:'ECDSA',namedCurve:'P-256'},false,['verify'])
 const s=dec(g.signature);if(s.length!==64||!await crypto.subtle.verify({name:'ECDSA',hash:'SHA-256'},k,s,p))throw new Error('Offline grant signature invalid.')
 await snapshotBound(g,c)
}
export async function storeVerifiedOfflineAuthorizationGrant(g:OfflineAuthorizationGrant,keys:Record<string,OfflineGrantTrustedKey>,c:OfflineGrantContext):Promise<void>{
 await verifyOfflineAuthorizationGrant(g,keys,c)
 const r:OfflineAuthorizationGrantRecord={grant_id:g.claims.grant_id,user_id:g.claims.user_id,device_id:g.claims.device_id,snapshot_id:g.claims.snapshot_id,issued_at:Date.parse(g.claims.issued_at),expires_at:Date.parse(g.claims.expires_at),signature:g.signature,signed_payload:g.signed_payload}
 await offlineDb.offlineGrants.put(r)
}
function unlockMsg(ch:string,g:OfflineAuthorizationGrant):Uint8Array<ArrayBuffer>{const raw=new TextEncoder().encode(['ARTTECHPOS-OFFLINE-UNLOCK-V1',ch,g.claims.grant_id,g.claims.user_id,g.claims.device_id].join('\\n'));const out=new Uint8Array(new ArrayBuffer(raw.length));out.set(raw);return out}
export interface OfflineWebAuthnAssertionInput {
 credentialId: string
 expectedCredentialId: string
 clientDataJSON: Uint8Array
 authenticatorData: Uint8Array
 signature: Uint8Array
 challenge: string
 origin: string
 rpId: string
 publicKeyX: string
 publicKeyY: string
}
export async function verifyOfflineWebAuthnAssertion(a: OfflineWebAuthnAssertionInput): Promise<void> {
 if(a.credentialId!==a.expectedCredentialId)throw new Error('Different passkey used.')
 const data=JSON.parse(new TextDecoder().decode(a.clientDataJSON)) as {type?:string;challenge?:string;origin?:string;crossOrigin?:boolean}
 if(data.type!=='webauthn.get'||data.challenge!==a.challenge||data.origin!==a.origin||data.crossOrigin===true)throw new Error('WebAuthn client data invalid.')
 const ad=a.authenticatorData;if(ad.length<37)throw new Error('Authenticator data truncated.')
 const rp=new Uint8Array(await crypto.subtle.digest('SHA-256',new TextEncoder().encode(a.rpId)))
 if(!eq(ad.slice(0,32),rp))throw new Error('RP ID hash mismatch.')
 if((ad[32]&5)!==5)throw new Error('Authenticator must assert user presence and user verification.')
 const cdBuffer=a.clientDataJSON.buffer.slice(a.clientDataJSON.byteOffset,a.clientDataJSON.byteOffset+a.clientDataJSON.byteLength) as ArrayBuffer
 const dh=new Uint8Array(await crypto.subtle.digest('SHA-256',cdBuffer)),signed=new Uint8Array(new ArrayBuffer(ad.length+dh.length));signed.set(ad);signed.set(dh,ad.length)
 const pk=await crypto.subtle.importKey('jwk',{kty:'EC',crv:'P-256',x:a.publicKeyX,y:a.publicKeyY,ext:true,key_ops:['verify']},{name:'ECDSA',namedCurve:'P-256'},false,['verify'])
 if(!await crypto.subtle.verify({name:'ECDSA',hash:'SHA-256'},pk,derRaw(a.signature),signed))throw new Error('WebAuthn assertion signature invalid.')
}

export async function unlockOfflineAuthorizationGrant(g:OfflineAuthorizationGrant,keys:Record<string,OfflineGrantTrustedKey>,c:OfflineGrantContext):Promise<OfflineUnlockResult>{
 if(!globalThis.isSecureContext||!crypto?.subtle||!navigator.credentials?.get||!globalThis.PublicKeyCredential)throw new Error('Secure WebAuthn browser required.')
 validate(g,c);const cb=crypto.getRandomValues(new Uint8Array(new ArrayBuffer(32))),ch=enc(cb)
 // Start the WebAuthn request synchronously from the click before awaiting IndexedDB or crypto.
 const pending=navigator.credentials.get({publicKey:{challenge:cb,rpId:g.claims.rp_id,timeout:60000,userVerification:'required',allowCredentials:[{type:'public-key',id:dec(g.claims.credential_id)}]}})
 const cred=await pending
 if(!(cred instanceof PublicKeyCredential)||!(cred.response instanceof AuthenticatorAssertionResponse))throw new Error('Invalid authenticator assertion.')
 await verifyOfflineAuthorizationGrant(g,keys,c)
 const d=await offlineDb.deviceKeys.get(c.deviceId);if(!d||d.user_id!==c.userId)throw new Error('Enrolled device key unavailable.');if(d.public_key_x!==g.claims.device_public_key_x||d.public_key_y!==g.claims.device_public_key_y)throw new Error('Enrolled device key does not match the signed grant.')
 const m=unlockMsg(ch,g),ds=await crypto.subtle.sign({name:'ECDSA',hash:'SHA-256'},d.private_key,m)
 const dp=await crypto.subtle.importKey('jwk',{kty:'EC',crv:'P-256',x:g.claims.device_public_key_x,y:g.claims.device_public_key_y,ext:true,key_ops:['verify']},{name:'ECDSA',namedCurve:'P-256'},false,['verify'])
 if(!await crypto.subtle.verify({name:'ECDSA',hash:'SHA-256'},dp,ds,m))throw new Error('Device key proof failed.')
 const r=cred.response
 await verifyOfflineWebAuthnAssertion({
  credentialId:enc(new Uint8Array(cred.rawId)),expectedCredentialId:g.claims.credential_id,
  clientDataJSON:new Uint8Array(r.clientDataJSON),authenticatorData:new Uint8Array(r.authenticatorData),
  signature:new Uint8Array(r.signature),challenge:ch,origin:g.claims.origin,rpId:g.claims.rp_id,
  publicKeyX:g.claims.passkey_public_key_x,publicKeyY:g.claims.passkey_public_key_y,
 })
 return {grantId:g.claims.grant_id,userId:g.claims.user_id,deviceId:g.claims.device_id,unlockedAt:Date.now(),scopes:[...g.claims.scopes]}
}
export function loadOfflineGrantTrustedKeys():Record<string,OfflineGrantTrustedKey>{
 const raw=(import.meta as ImportMeta&{env:Record<string,string|undefined>}).env.VITE_OFFLINE_GRANT_PUBLIC_KEYS
 if(!raw)return {};try{return JSON.parse(raw) as Record<string,OfflineGrantTrustedKey>}catch{throw new Error('VITE_OFFLINE_GRANT_PUBLIC_KEYS must be valid JSON.')}
}

export async function loadLatestStoredOfflineAuthorizationGrant(userId: string, deviceId: string): Promise<OfflineAuthorizationGrant | null> {
 const rows = await offlineDb.offlineGrants.where('device_id').equals(deviceId).toArray()
 const row = rows.filter(item => item.user_id === userId && item.expires_at > Date.now()).sort((a,b) => b.issued_at-a.issued_at)[0]
 if (!row) return null
 const claims = JSON.parse(new TextDecoder().decode(dec(row.signed_payload))) as OfflineAuthorizationGrant['claims']
 return { claims, signature: row.signature, signed_payload: row.signed_payload }
}
