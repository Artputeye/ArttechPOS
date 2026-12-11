import { useCallback, useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import {
  createOfflineChallenge,
  issueOfflineSnapshot,
  issueOfflineAuthorizationGrant,
  listMyOfflineDevices,
  listOfflinePasskeys,
  revokeOfflinePasskey,
  verifyOfflineSnapshot,
  type OfflineDevice,
  type OfflinePasskey,
  type OfflineAuthorizationGrant,
} from './api'
import { signOfflineDeviceChallenge } from '../../offline/device'
import { registerOfflinePasskey } from '../../offline/passkey'
import { offlineDb, storeSignedCatalogueSnapshot } from '../../offline/db'
import { loadLatestStoredOfflineAuthorizationGrant, loadOfflineGrantTrustedKeys, storeVerifiedOfflineAuthorizationGrant, unlockOfflineAuthorizationGrant, type OfflineGrantContext } from '../../offline/grant'

interface Props { accessToken: string; userId: string }

export function OfflineSnapshotPanel({ accessToken, userId }: Props) {
  const { t } = useTranslation()
  const [devices, setDevices] = useState<OfflineDevice[]>([])
  const [passkeysByDevice, setPasskeysByDevice] = useState<Record<string, OfflinePasskey[]>>({})
  const [grantsByDevice, setGrantsByDevice] = useState<Record<string, import('./api').OfflineAuthorizationGrant>>({})
  const [grantBusyDeviceId, setGrantBusyDeviceId] = useState('')
  const [unlockedDeviceId, setUnlockedDeviceId] = useState('')
  const [busy, setBusy] = useState(false)
  const [passkeyBusyDeviceId, setPasskeyBusyDeviceId] = useState('')
  const [pendingPasskeyDeviceId, setPendingPasskeyDeviceId] = useState('')
  const [passkeyPassword, setPasskeyPassword] = useState('')
  const [error, setError] = useState('')
  const [feedback, setFeedback] = useState('')

  const reload = useCallback(async () => {
    try {
      const rows = await listMyOfflineDevices(accessToken)
      setDevices(rows)
      const passkeyEntries = await Promise.all(rows
        .filter(device => !device.revoked_at)
        .map(async device => [device.id, await listOfflinePasskeys(accessToken, device.id)] as const))
      setPasskeysByDevice(Object.fromEntries(passkeyEntries))
      const grants = await Promise.all(rows.filter(device => !device.revoked_at).map(async device => [device.id, await loadLatestStoredOfflineAuthorizationGrant(userId, device.id)] as const))
      const nextGrants: Record<string, OfflineAuthorizationGrant> = {}
      for (const [id, grant] of grants) if (grant) nextGrants[id] = grant
      setGrantsByDevice(nextGrants)
      setError('')
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : t('offline.loadFailed'))
    }
  }, [accessToken, t, userId])

  useEffect(() => {
    let active = true
    void listMyOfflineDevices(accessToken)
      .then(async rows => {
        const passkeyEntries = await Promise.all(rows
          .filter(device => !device.revoked_at)
          .map(async device => [device.id, await listOfflinePasskeys(accessToken, device.id)] as const))
        if (active) {
          setDevices(rows)
          setPasskeysByDevice(Object.fromEntries(passkeyEntries))
      const grants = await Promise.all(rows.filter(device => !device.revoked_at).map(async device => [device.id, await loadLatestStoredOfflineAuthorizationGrant(userId, device.id)] as const))
      const nextGrants: Record<string, OfflineAuthorizationGrant> = {}
      for (const [id, grant] of grants) if (grant) nextGrants[id] = grant
      setGrantsByDevice(nextGrants)
        }
      })
      .catch(cause => {
        if (active) setError(cause instanceof Error ? cause.message : t('offline.loadFailed'))
      })
    return () => { active = false }
  }, [accessToken, t, userId])

  async function refreshSnapshot(device: OfflineDevice) {
    setBusy(true); setError(''); setFeedback('')
    try {
      const challenge = await createOfflineChallenge(accessToken, device.id)
      const signature = await signOfflineDeviceChallenge(device.id, challenge.nonce)
      const snapshot = await issueOfflineSnapshot(accessToken, {
        device_id: device.id, challenge_id: challenge.challenge_id, signature,
      })
      if (snapshot.claims.user_id !== userId || snapshot.claims.device_id !== device.id) {
        throw new Error('The server returned a snapshot for a different user or device.')
      }
      const verification = await verifyOfflineSnapshot(accessToken, snapshot)
      if (!verification.valid || verification.snapshot_id !== snapshot.claims.snapshot_id) {
        throw new Error('The server could not verify the issued offline snapshot.')
      }
      await storeSignedCatalogueSnapshot(snapshot)
      await offlineDb.offlineGrants.where('device_id').equals(device.id).delete()
      setGrantsByDevice(previous => { const next = { ...previous }; delete next[device.id]; return next })
      setUnlockedDeviceId('')
      setFeedback(t('offline.snapshotSaved', {
        count: snapshot.claims.catalogue.length,
        expires: new Date(snapshot.claims.expires_at).toLocaleString(),
      }))
      await reload()
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : t('offline.snapshotFailed'))
    } finally { setBusy(false) }
  }

  async function prepareOfflineGrant(device: OfflineDevice) {
    setGrantBusyDeviceId(device.id); setError(''); setFeedback('')
    try {
      const keys = loadOfflineGrantTrustedKeys()
      if (!Object.keys(keys).length) throw new Error('Trusted offline grant public keys are not configured in this frontend build.')
      if (!(passkeysByDevice[device.id] ?? []).some(passkey => !passkey.revoked_at)) throw new Error('Register an active passkey before issuing offline access.')
      const snapshots = await offlineDb.signedSnapshots.where('device_id').equals(device.id).toArray()
      const snapshot = snapshots.filter(item => item.user_id === userId && item.expires_at > Date.now()).sort((a, b) => b.issued_at - a.issued_at)[0]
      if (!snapshot) throw new Error('Refresh the signed catalogue snapshot before preparing offline access.')
      const grant = await issueOfflineAuthorizationGrant(accessToken, device.id, snapshot.snapshot_id)
      const context: OfflineGrantContext = { userId, deviceId: device.id }
      await storeVerifiedOfflineAuthorizationGrant(grant, keys, context)
      setGrantsByDevice(previous => ({ ...previous, [device.id]: grant }))
      setUnlockedDeviceId('')
      setFeedback(t('offline.grantIssued', { expires: new Date(grant.claims.expires_at).toLocaleString() }))
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : t('offline.grantIssueFailed'))
    } finally { setGrantBusyDeviceId('') }
  }

  async function unlockOffline(device: OfflineDevice) {
    const grant = grantsByDevice[device.id]
    if (!grant) { setError(t('offline.noOfflineGrant')); return }
    setError(''); setFeedback('')
    try {
      const result = await unlockOfflineAuthorizationGrant(grant, loadOfflineGrantTrustedKeys(), { userId, deviceId: device.id })
      setUnlockedDeviceId(device.id)
      setFeedback(t('offline.unlockedInMemory', { expires: new Date(result.unlockedAt).toLocaleString() }))
    } catch (cause) {
      setUnlockedDeviceId('')
      setError(cause instanceof Error ? cause.message : t('offline.unlockFailed'))
    }
  }
  async function enrollPasskey(device: OfflineDevice) {
    if (!passkeyPassword) {
      setError(t('offline.passkeyPasswordRequired'))
      return
    }
    setPasskeyBusyDeviceId(device.id); setError(''); setFeedback('')
    try {
      await registerOfflinePasskey(accessToken, device.id, passkeyPassword)
      setFeedback(t('offline.passkeyRegistered', { name: device.display_name }))
      setPendingPasskeyDeviceId('')
      await reload()
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : t('offline.passkeyRegistrationFailed'))
    } finally {
      setPasskeyBusyDeviceId('')
      setPasskeyPassword('')
    }
  }

  async function revokePasskey(device: OfflineDevice, passkey: OfflinePasskey) {
    if (!window.confirm(t('offline.confirmRevokePasskey'))) return
    setPasskeyBusyDeviceId(device.id); setError(''); setFeedback('')
    try {
      await revokeOfflinePasskey(accessToken, device.id, passkey.id)
      await offlineDb.offlineGrants.where('device_id').equals(device.id).delete()
      setGrantsByDevice(previous => { const next = { ...previous }; delete next[device.id]; return next })
      setUnlockedDeviceId('')
      setFeedback(t('offline.passkeyRevoked'))
      await reload()
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : t('offline.passkeyRevokeFailed'))
    } finally { setPasskeyBusyDeviceId('') }
  }

  return (
    <section className="mt-6 rounded-2xl border border-slate-200 bg-white p-5 shadow-sm sm:p-6">
      <div className="mb-4">
        <p className="text-xs font-semibold uppercase tracking-[0.16em] text-slate-500">{t('offline.eyebrow')}</p>
        <h2 className="mt-1 text-xl font-semibold text-slate-950">{t('offline.snapshotTitle')}</h2>
        <p className="mt-1 text-sm leading-6 text-slate-600">{t('offline.snapshotDescription')}</p>
      </div>
      {error && <p role="alert" className="mb-3 rounded-lg bg-rose-50 px-3 py-2 text-sm text-rose-700">{error}</p>}
      {feedback && <p role="status" className="mb-3 rounded-lg bg-emerald-50 px-3 py-2 text-sm text-emerald-700">{feedback}</p>}
      <div className="divide-y divide-slate-100">
        {devices.filter(device => !device.revoked_at).map(device => {
          const activePasskeys = (passkeysByDevice[device.id] ?? []).filter(passkey => !passkey.revoked_at)
          const enrolling = pendingPasskeyDeviceId === device.id
          const grantReady = !!grantsByDevice[device.id]
          return (
            <div key={device.id} className="py-3">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="min-w-0">
                  <p className="text-sm font-semibold text-slate-800">{device.display_name}</p>
                  <p className="text-xs text-slate-500">{device.last_snapshot_at ? t('offline.lastSnapshotAt', { date: new Date(device.last_snapshot_at).toLocaleString() }) : t('offline.noSnapshot')}</p>
                </div>
                <div className="flex flex-wrap items-center gap-2">
                  <button
                    type="button"
                    disabled={busy || !!passkeyBusyDeviceId}
                    onClick={() => { setPendingPasskeyDeviceId(device.id); setPasskeyPassword(''); setError('') }}
                    className="rounded-lg border border-slate-300 px-3 py-2 text-sm font-semibold text-slate-700 hover:bg-slate-50 disabled:opacity-50"
                  >
                    {passkeyBusyDeviceId === device.id ? t('offline.registeringPasskey') : t('offline.registerPasskey')}
                  </button>
                  <button type="button" disabled={grantBusyDeviceId === device.id || !activePasskeys.length} onClick={() => void prepareOfflineGrant(device)} className="rounded-lg border border-indigo-200 px-3 py-2 text-sm font-semibold text-indigo-700 hover:bg-indigo-50 disabled:opacity-50">
                    {grantBusyDeviceId === device.id ? t('offline.preparingGrant') : t('offline.prepareOfflineAccess')}
                  </button>
                  <button type="button" disabled={!grantReady || !!grantBusyDeviceId || unlockedDeviceId === device.id} onClick={() => void unlockOffline(device)} className="rounded-lg border border-emerald-200 px-3 py-2 text-sm font-semibold text-emerald-700 hover:bg-emerald-50 disabled:opacity-50">
                    {unlockedDeviceId === device.id ? t('offline.offlineUnlocked') : t('offline.unlockOffline')}
                  </button>
                  <button
                    type="button"
                    disabled={busy || !!passkeyBusyDeviceId}
                    onClick={() => void refreshSnapshot(device)}
                    className="rounded-lg bg-slate-900 px-4 py-2 text-sm font-semibold text-white hover:bg-orange-600 disabled:opacity-50"
                  >
                    {busy ? t('offline.refreshing') : t('offline.refreshSnapshot')}
                  </button>
                </div>
              </div>
              {enrolling && (
                <form
                  className="mt-3 flex flex-wrap items-end gap-2 rounded-lg border border-slate-200 bg-slate-50 p-3"
                  onSubmit={event => { event.preventDefault(); void enrollPasskey(device) }}
                >
                  <label className="min-w-[220px] flex-1 text-xs font-semibold text-slate-700">
                    {t('offline.passkeyPasswordLabel')}
                    <input
                      type="password"
                      autoComplete="current-password"
                      value={passkeyPassword}
                      onChange={event => setPasskeyPassword(event.target.value)}
                      className="mt-1 w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm font-normal text-slate-900 outline-none focus:border-slate-500"
                    />
                  </label>
                  <button
                    type="button"
                    disabled={!!passkeyBusyDeviceId}
                    onClick={() => { setPendingPasskeyDeviceId(''); setPasskeyPassword('') }}
                    className="rounded-lg border border-slate-300 px-3 py-2 text-sm font-semibold text-slate-700 hover:bg-white disabled:opacity-50"
                  >
                    {t('offline.cancel')}
                  </button>
                  <button
                    type="submit"
                    disabled={!!passkeyBusyDeviceId || !passkeyPassword}
                    className="rounded-lg bg-slate-900 px-3 py-2 text-sm font-semibold text-white hover:bg-orange-600 disabled:opacity-50"
                  >
                    {passkeyBusyDeviceId === device.id ? t('offline.registeringPasskey') : t('offline.continuePasskey')}
                  </button>
                </form>
              )}
              <div className="mt-3 rounded-lg bg-slate-50 px-3 py-2">
                <p className="text-xs font-semibold text-slate-600">{t('offline.registeredPasskeys')}</p>
                {activePasskeys.length ? activePasskeys.map(passkey => (
                  <div key={passkey.id} className="mt-2 flex flex-wrap items-center justify-between gap-2">
                    <span className="text-xs text-slate-600">{t('offline.passkeyCreatedAt', { date: new Date(passkey.created_at).toLocaleString() })}</span>
                    <button
                      type="button"
                      disabled={busy || !!passkeyBusyDeviceId}
                      onClick={() => void revokePasskey(device, passkey)}
                      className="rounded-md border border-rose-200 px-2 py-1 text-xs font-semibold text-rose-700 hover:bg-rose-50 disabled:opacity-50"
                    >
                      {t('offline.revokePasskey')}
                    </button>
                  </div>
                )) : <p className="mt-1 text-xs text-slate-500">{t('offline.noPasskeys')}</p>}
              </div>
            </div>
          )
        })}
        {!devices.some(device => !device.revoked_at) && <p className="py-5 text-sm text-slate-500">{t('offline.noAssignedDevices')}</p>}
      </div>
      <p className="mt-3 text-xs leading-5 text-slate-500">{t('offline.passkeyRegistrationNote')}</p>
      <p className="mt-2 text-xs leading-5 text-slate-500">{t('offline.offlineCheckoutStillDisabled')}</p>
    </section>
  )
}
