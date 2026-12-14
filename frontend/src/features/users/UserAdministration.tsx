import { useCallback, useEffect, useState, type FormEvent } from 'react'
import { useTranslation } from 'react-i18next'
import {
  assignUserRole,
  createUser,
  getUserDetail,
  listUsers,
  resetUserPassword,
  updateUserProfile,
  updateUserStatus,
  type ManagedUser,
} from './api'

interface Props {
  accessToken: string
}

export function UserAdministration({ accessToken }: Props) {
  const { t, i18n } = useTranslation()
  const [users, setUsers] = useState<ManagedUser[]>([])
  const [loading, setLoading] = useState(true)
  const [saving, setSaving] = useState(false)
  const [error, setError] = useState('')
  const [feedback, setFeedback] = useState('')
  const [selectedUser, setSelectedUser] = useState<ManagedUser | null>(null)
  const [editingUser, setEditingUser] = useState<ManagedUser | null>(null)
  const [editDisplayName, setEditDisplayName] = useState('')
  const [editEmail, setEditEmail] = useState('')
  const [editReason, setEditReason] = useState('')
  const [username, setUsername] = useState('')
  const [email, setEmail] = useState('')
  const [displayName, setDisplayName] = useState('')
  const [role, setRole] = useState('cashier')
  const [temporaryPassword, setTemporaryPassword] = useState('')

  const reload = useCallback(async () => {
    setLoading(true)
    try {
      setUsers(await listUsers(accessToken))
      setError('')
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : t('users.loadFailed'))
    } finally {
      setLoading(false)
    }
  }, [accessToken, t])

  useEffect(() => {
    let cancelled = false
    void listUsers(accessToken)
      .then((items) => { if (!cancelled) setUsers(items) })
      .catch((cause: unknown) => { if (!cancelled) setError(cause instanceof Error ? cause.message : t('users.loadFailed')) })
      .finally(() => { if (!cancelled) setLoading(false) })
    return () => { cancelled = true }
  }, [accessToken, t])

  async function handleDetails(user: ManagedUser) {
    setError('')
    try {
      setSelectedUser(await getUserDetail(accessToken, user.id))
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : t('users.loadFailed'))
    }
  }

  function beginEdit(user: ManagedUser) {
    setEditingUser(user)
    setEditDisplayName(user.display_name)
    setEditEmail(user.email ?? '')
    setEditReason('')
    setError('')
    setSelectedUser(null)
  }

  async function handleEdit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (!editingUser) return
    setSaving(true)
    setError('')
    setFeedback('')
    try {
      await updateUserProfile(accessToken, editingUser.id, {
        display_name: editDisplayName.trim(),
        email: editEmail.trim(),
        reason: editReason.trim(),
      })
      setEditingUser(null)
      setFeedback(t('users.updated'))
      await reload()
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : t('users.saveFailed'))
    } finally {
      setSaving(false)
    }
  }
  async function handleCreate(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    setSaving(true)
    setError('')
    setFeedback('')
    try {
      await createUser(accessToken, {
        username, email, display_name: displayName, role_code: role,
        temporary_password: temporaryPassword,
      })
      setUsername('')
      setEmail('')
      setDisplayName('')
      setTemporaryPassword('')
      setFeedback(t('users.created'))
      await reload()
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : t('users.saveFailed'))
    } finally {
      setSaving(false)
    }
  }

  async function handleStatus(user: ManagedUser) {
    const next = !user.is_active
    if (!window.confirm(next ? t('users.confirmActivate') : t('users.confirmDeactivate'))) return
    const reason = window.prompt(t('users.reasonPrompt'))
    if (!reason) return
    setSaving(true)
    setError('')
    try {
      await updateUserStatus(accessToken, user.id, next, reason)
      await reload()
      setFeedback(t('users.updated'))
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : t('users.saveFailed'))
    } finally {
      setSaving(false)
    }
  }

  async function handleRole(user: ManagedUser, nextRole: string) {
    if (user.roles.includes(nextRole)) return
    const reason = window.prompt(t('users.reasonPrompt'))
    if (!reason) return
    setSaving(true)
    setError('')
    try {
      await assignUserRole(accessToken, user.id, nextRole, reason)
      await reload()
      setFeedback(t('users.updated'))
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : t('users.saveFailed'))
    } finally {
      setSaving(false)
    }
  }

  async function handleReset(user: ManagedUser) {
    const newPassword = window.prompt(t('users.temporaryPasswordPrompt'))
    if (!newPassword) return
    const reason = window.prompt(t('users.reasonPrompt'))
    if (!reason) return
    setSaving(true)
    setError('')
    try {
      await resetUserPassword(accessToken, user.id, newPassword, reason)
      await reload()
      setFeedback(t('users.passwordReset'))
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : t('users.saveFailed'))
    } finally {
      setSaving(false)
    }
  }

  return (
    <section className="mt-6 rounded-2xl border border-slate-200 bg-white p-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-base font-semibold text-slate-950">{t('users.title')}</h2>
          <p className="mt-1 text-sm text-slate-500">{t('users.description')}</p>
        </div>
        <button type="button" onClick={() => { setLoading(true); void reload() }} disabled={loading || saving} className="rounded-lg border border-slate-300 px-3 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50 disabled:opacity-50">
          {t('users.refresh')}
        </button>
      </div>

      {error && <p className="mt-4 rounded-lg bg-rose-50 px-3 py-2 text-sm text-rose-700" role="alert">{error}</p>}
      {feedback && <p className="mt-4 rounded-lg bg-emerald-50 px-3 py-2 text-sm text-emerald-700" role="status">{feedback}</p>}

      {selectedUser && (
        <div className="mt-5 rounded-lg border border-slate-200 bg-slate-50 p-4" aria-live="polite">
          <div className="flex items-center justify-between gap-3">
            <h3 className="text-sm font-semibold text-slate-900">{t('users.details')}: {selectedUser.display_name}</h3>
            <button type="button" onClick={() => setSelectedUser(null)} className="text-xs font-medium text-slate-600 hover:text-slate-900">{t('users.close')}</button>
          </div>
          <dl className="mt-3 grid gap-3 text-sm sm:grid-cols-2 lg:grid-cols-3">
            <div><dt className="text-xs text-slate-500">{t('users.username')}</dt><dd className="font-medium text-slate-800">{selectedUser.username}</dd></div>
            <div><dt className="text-xs text-slate-500">{t('users.email')}</dt><dd className="font-medium text-slate-800">{selectedUser.email || 'â€”'}</dd></div>
            <div><dt className="text-xs text-slate-500">{t('users.role')}</dt><dd className="font-medium text-slate-800">{selectedUser.roles.join(', ') || 'â€”'}</dd></div>
            <div><dt className="text-xs text-slate-500">{t('users.createdAt')}</dt><dd className="font-medium text-slate-800">{new Date(selectedUser.created_at).toLocaleString(i18n.language === "th" ? "th-TH" : "en-US")}</dd></div>
            <div><dt className="text-xs text-slate-500">{t('users.lastLogin')}</dt><dd className="font-medium text-slate-800">{selectedUser.last_login_at ? new Date(selectedUser.last_login_at).toLocaleString(i18n.language === "th" ? "th-TH" : "en-US") : 'â€”'}</dd></div>
            <div><dt className="text-xs text-slate-500">{t('users.status')}</dt><dd className="font-medium text-slate-800">{selectedUser.is_active ? t('users.active') : t('users.inactive')}</dd></div>
          </dl>
        </div>
      )}
      {editingUser && (
        <form onSubmit={handleEdit} className="mt-5 grid gap-3 rounded-lg border border-orange-200 bg-orange-50/50 p-4 sm:grid-cols-2" aria-label={t('users.editTitle')}>
          <div className="sm:col-span-2 flex items-center justify-between gap-3">
            <h3 className="text-sm font-semibold text-slate-900">{t('users.editTitle')}: {editingUser.username}</h3>
            <button type="button" onClick={() => setEditingUser(null)} className="text-xs font-medium text-slate-600 hover:text-slate-900">{t('users.cancel')}</button>
          </div>
          <label className="grid gap-1 text-sm font-medium text-slate-700">{t('users.displayName')}
            <input required minLength={1} maxLength={160} value={editDisplayName} onChange={event => setEditDisplayName(event.target.value)} className="rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm font-normal" />
          </label>
          <label className="grid gap-1 text-sm font-medium text-slate-700">{t('users.email')}
            <input type="email" maxLength={254} value={editEmail} onChange={event => setEditEmail(event.target.value)} className="rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm font-normal" />
          </label>
          <label className="grid gap-1 text-sm font-medium text-slate-700 sm:col-span-2">{t('users.reasonPrompt')}
            <input required minLength={10} maxLength={500} value={editReason} onChange={event => setEditReason(event.target.value)} placeholder={t('users.reasonPlaceholder')} className="rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm font-normal" />
          </label>
          <div className="flex gap-2 sm:col-span-2">
            <button type="submit" disabled={saving || !editDisplayName.trim() || editReason.trim().length < 10} className="rounded-lg bg-slate-900 px-4 py-2 text-sm font-semibold text-white hover:bg-orange-600 disabled:opacity-50">{saving ? t('users.saving') : t('users.saveEdit')}</button>
            <button type="button" onClick={() => setEditingUser(null)} disabled={saving} className="rounded-lg border border-slate-300 bg-white px-4 py-2 text-sm font-medium text-slate-700">{t('users.cancel')}</button>
          </div>
        </form>
      )}
      <form onSubmit={handleCreate} className="mt-5 grid gap-3 rounded-lg bg-slate-50 p-4 sm:grid-cols-2 lg:grid-cols-3">
        <h3 className="sm:col-span-2 lg:col-span-3 text-sm font-semibold text-slate-800">{t('users.createTitle')}</h3>
        <input aria-label={t('users.username')} placeholder={t('users.username')} required minLength={3} maxLength={80} value={username} onChange={(event) => setUsername(event.target.value)} className="rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm" />
        <input aria-label={t('users.displayName')} placeholder={t('users.displayName')} required maxLength={160} value={displayName} onChange={(event) => setDisplayName(event.target.value)} className="rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm" />
        <input aria-label={t('users.email')} placeholder={t('users.email')} type="email" value={email} onChange={(event) => setEmail(event.target.value)} className="rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm" />
        <select aria-label={t('users.role')} value={role} onChange={(event) => setRole(event.target.value)} className="rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm">
          <option value="cashier">{t('users.cashier')}</option>
          <option value="manager">{t('users.manager')}</option>
        </select>
        <input aria-label={t('users.temporaryPassword')} placeholder={t('users.temporaryPassword')} type="password" autoComplete="new-password" minLength={8} maxLength={128} required value={temporaryPassword} onChange={(event) => setTemporaryPassword(event.target.value)} className="rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm" />
        <button type="submit" disabled={saving} className="rounded-lg bg-slate-900 px-4 py-2 text-sm font-semibold text-white hover:bg-orange-600 disabled:opacity-50">
          {saving ? t('users.saving') : t('users.create')}
        </button>
      </form>

      <div className="mt-5 overflow-x-auto">
        {loading ? <p className="py-6 text-sm text-slate-500">{t('users.loading')}</p> : (
          <table className="w-full min-w-[760px] text-left text-sm">
            <thead className="border-b border-slate-200 text-xs uppercase tracking-wide text-slate-500">
              <tr>
                <th className="px-3 py-3">{t('users.account')}</th>
                <th className="px-3 py-3">{t('users.role')}</th>
                <th className="px-3 py-3">{t('users.status')}</th>
                <th className="px-3 py-3">{t('users.actions')}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {users.map((user) => (
                <tr key={user.id}>
                  <td className="px-3 py-3">
                    <p className="font-medium text-slate-900">{user.display_name}</p>
                    <p className="text-xs text-slate-500">{user.username}{user.email ? ` · ${user.email}` : ''}</p>
                    {user.password_reset_required && <p className="mt-1 text-xs text-amber-700">{t('users.resetRequired')}</p>}
                  </td>
                  <td className="px-3 py-3">
                    <select aria-label={t('users.roleFor', { name: user.username })} disabled={saving} value={user.roles[0] ?? 'cashier'} onChange={(event) => void handleRole(user, event.target.value)} className="rounded-md border border-slate-300 px-2 py-1.5 text-sm">
                      <option value="cashier">{t('users.cashier')}</option>
                      <option value="manager">{t('users.manager')}</option>
                    </select>
                  </td>
                  <td className="px-3 py-3">
                    <span className={user.is_active ? 'rounded-full bg-emerald-50 px-2.5 py-1 text-xs font-medium text-emerald-700' : 'rounded-full bg-slate-100 px-2.5 py-1 text-xs font-medium text-slate-600'}>
                      {user.is_active ? t('users.active') : t('users.inactive')}
                    </span>
                  </td>
                  <td className="px-3 py-3">
                    <div className="flex flex-wrap gap-2">
                      <button type="button" disabled={saving} onClick={() => beginEdit(user)} className="rounded-md border border-orange-300 px-2.5 py-1.5 text-xs font-medium text-orange-700 hover:bg-orange-50 disabled:opacity-50">{t('users.edit')}</button>
                      <button type="button" onClick={() => void handleDetails(user)} className="rounded-md border border-slate-300 px-2.5 py-1.5 text-xs font-medium text-slate-700">{t('users.details')}</button>
                      <button type="button" disabled={saving} onClick={() => void handleStatus(user)} className="rounded-md border border-slate-300 px-2.5 py-1.5 text-xs font-medium text-slate-700 disabled:opacity-50">
                        {user.is_active ? t('users.deactivate') : t('users.activate')}
                      </button>
                      <button type="button" disabled={saving} onClick={() => void handleReset(user)} className="rounded-md border border-slate-300 px-2.5 py-1.5 text-xs font-medium text-slate-700 disabled:opacity-50">
                        {t('users.resetPassword')}
                      </button>
                    </div>
                  </td>
                </tr>
              ))}
              {users.length === 0 && <tr><td colSpan={4} className="px-3 py-8 text-center text-sm text-slate-500">{t('users.empty')}</td></tr>}
            </tbody>
          </table>
        )}
      </div>
    </section>
  )
}
