import { useCallback, useEffect, useState, type FormEvent } from 'react'
import { useTranslation } from 'react-i18next'
import { listUsers, type ManagedUser } from '../users/api'
import {
  enrollOfflineDevice, listOfflineDevices, revokeOfflineDevice,
  type OfflineDevice,
} from './api'
import { generateOfflineDeviceKey, saveOfflineDeviceKey } from '../../offline/device'

interface Props { accessToken: string }

export function OfflineDeviceManagement({ accessToken }: Props) {
  const { t } = useTranslation()
  const [devices, setDevices] = useState<OfflineDevice[]>([])
  const [users, setUsers] = useState<ManagedUser[]>([])
  const [displayName, setDisplayName] = useState('')
  const [assignedUserId, setAssignedUserId] = useState('')
  const [loading, setLoading] = useState(true)
  const [saving, setSaving] = useState(false)
  const [error, setError] = useState('')
  const [feedback, setFeedback] = useState('')

  const reload = useCallback(async () => {
    setLoading(true)
    try {
      const [deviceRows, userRows] = await Promise.all([
        listOfflineDevices(accessToken),
        listUsers(accessToken),
      ])
      setDevices(deviceRows)
      const eligible = userRows.filter(user => user.is_active && !user.password_reset_required)
      setUsers(eligible)
      if (!assignedUserId && eligible.length) setAssignedUserId(eligible[0].id)
      setError('')
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : t('offline.loadFailed'))
    } finally {
      setLoading(false)
    }
  }, [accessToken, assignedUserId, t])

  useEffect(() => {
    let active = true
    Promise.all([listOfflineDevices(accessToken), listUsers(accessToken)])
      .then(([deviceRows, userRows]) => {
        if (!active) return
        setDevices(deviceRows)
        const eligible = userRows.filter(user => user.is_active && !user.password_reset_required)
        setUsers(eligible)
        setAssignedUserId(current => current || eligible[0]?.id || '')
      })
      .catch(cause => { if (active) setError(cause instanceof Error ? cause.message : t('offline.loadFailed')) })
      .finally(() => { if (active) setLoading(false) })
    return () => { active = false }
  }, [accessToken, t])

  async function handleEnroll(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (!assignedUserId || !displayName.trim()) return
    setSaving(true)
    setError('')
    setFeedback('')
    let enrolledDeviceId: string | null = null
    try {
      const key = await generateOfflineDeviceKey()
      const device = await enrollOfflineDevice(accessToken, {
        device_code: crypto.randomUUID(),
        display_name: displayName.trim(),
        assigned_user_id: assignedUserId,
        public_key_x: key.publicKeyX,
        public_key_y: key.publicKeyY,
      })
      enrolledDeviceId = device.id
      await saveOfflineDeviceKey(device.id, assignedUserId, key)
      setDisplayName('')
      setFeedback(t('offline.deviceEnrolled'))
      await reload()
    } catch (cause) {
      let message = cause instanceof Error ? cause.message : t('offline.enrollFailed')
      if (enrolledDeviceId) {
        try {
          await revokeOfflineDevice(accessToken, enrolledDeviceId, 'Device key could not be stored in this browser.')
        } catch {
          message = t('offline.keyStorageRollbackFailed')
        }
      }
      setError(message)
    } finally {
      setSaving(false)
    }
  }

  async function handleRevoke(device: OfflineDevice) {
    if (!window.confirm(t('offline.confirmRevoke', { name: device.display_name }))) return
    const reason = window.prompt(t('offline.revokeReason'))
    if (!reason || reason.trim().length < 10) return
    setSaving(true)
    setError('')
    try {
      await revokeOfflineDevice(accessToken, device.id, reason)
      setFeedback(t('offline.deviceRevoked'))
      await reload()
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : t('offline.revokeFailed'))
    } finally {
      setSaving(false)
    }
  }

  return (
    <section className="mt-6 rounded-2xl border border-slate-200 bg-white p-5 shadow-sm sm:p-6">
      <div className="mb-5">
        <p className="text-xs font-semibold uppercase tracking-[0.16em] text-slate-500">{t('offline.eyebrow')}</p>
        <h2 className="mt-1 text-xl font-semibold text-slate-950">{t('offline.devicesTitle')}</h2>
        <p className="mt-1 text-sm leading-6 text-slate-600">{t('offline.devicesDescription')}</p>
      </div>
      {error && <p role="alert" className="mb-4 rounded-lg bg-rose-50 px-3 py-2 text-sm text-rose-700">{error}</p>}
      {feedback && <p role="status" className="mb-4 rounded-lg bg-emerald-50 px-3 py-2 text-sm text-emerald-700">{feedback}</p>}
      <form onSubmit={handleEnroll} className="grid gap-3 rounded-xl bg-slate-50 p-4 sm:grid-cols-[1fr_1fr_auto] sm:items-end">
        <label className="grid gap-1 text-sm font-medium text-slate-700">
          {t('offline.deviceName')}
          <input required maxLength={120} value={displayName} onChange={event => setDisplayName(event.target.value)} className="rounded-lg border border-slate-300 bg-white px-3 py-2.5 font-normal outline-none focus:border-slate-500" />
        </label>
        <label className="grid gap-1 text-sm font-medium text-slate-700">
          {t('offline.assignedUser')}
          <select required value={assignedUserId} onChange={event => setAssignedUserId(event.target.value)} className="rounded-lg border border-slate-300 bg-white px-3 py-2.5 font-normal outline-none focus:border-slate-500">
            {users.map(user => <option key={user.id} value={user.id}>{user.display_name} ({user.username})</option>)}
          </select>
        </label>
        <button type="submit" disabled={saving || !users.length || !displayName.trim()} className="rounded-lg bg-slate-900 px-4 py-2.5 text-sm font-semibold text-white hover:bg-orange-600 disabled:cursor-not-allowed disabled:bg-slate-300">
          {saving ? t('offline.enrolling') : t('offline.enrollDevice')}
        </button>
      </form>
      <p className="mt-3 text-xs leading-5 text-slate-500">{t('offline.keyStorageNote')}</p>
      <div className="mt-5 overflow-x-auto">
        <table className="w-full min-w-[620px] text-left text-sm">
          <thead className="border-b border-slate-200 text-xs uppercase tracking-wide text-slate-500">
            <tr><th className="py-2 pr-3">{t('offline.deviceName')}</th><th className="py-2 pr-3">{t('offline.assignedUser')}</th><th className="py-2 pr-3">{t('offline.status')}</th><th className="py-2 pr-3">{t('offline.lastSnapshot')}</th><th className="py-2 text-right">{t('offline.actions')}</th></tr>
          </thead>
          <tbody className="divide-y divide-slate-100">
            {devices.map(device => (
              <tr key={device.id}>
                <td className="py-3 pr-3 font-medium text-slate-800">{device.display_name}</td>
                <td className="py-3 pr-3 text-slate-600">{device.assigned_user_name ?? '—'}</td>
                <td className="py-3 pr-3">{device.revoked_at ? t('offline.revoked') : t('offline.active')}</td>
                <td className="py-3 pr-3 text-slate-600">{device.last_snapshot_at ? new Date(device.last_snapshot_at).toLocaleString() : '—'}</td>
                <td className="py-3 text-right">{!device.revoked_at && <button type="button" disabled={saving} onClick={() => void handleRevoke(device)} className="rounded-lg border border-rose-200 px-3 py-1.5 text-xs font-semibold text-rose-700 hover:bg-rose-50 disabled:opacity-50">{t('offline.revoke')}</button>}</td>
              </tr>
            ))}
            {!loading && !devices.length && <tr><td colSpan={5} className="py-6 text-center text-slate-500">{t('offline.noDevices')}</td></tr>}
          </tbody>
        </table>
      </div>
    </section>
  )
}
