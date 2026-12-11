import { useEffect, useState, type FormEvent } from 'react'
import { useTranslation } from 'react-i18next'
import { AuthApiError } from '../../auth/api'
import { loadTaxConfiguration, saveTaxConfiguration, type TaxConfiguration } from './api'

type Props = { accessToken: string }
export function TaxConfigurationPanel({ accessToken }: Props) {
  const { t, i18n } = useTranslation()
  const [current, setCurrent] = useState<TaxConfiguration | null>(null)
  const [status, setStatus] = useState<'not_registered' | 'registered'>('not_registered')
  const [mode, setMode] = useState<'not_applicable' | 'vat_inclusive' | 'vat_exclusive'>('not_applicable')
  const [reason, setReason] = useState('')
  const [loading, setLoading] = useState(true)
  const [saving, setSaving] = useState(false)
  const [error, setError] = useState('')
  const [feedback, setFeedback] = useState('')

  const refresh = async () => {
    const config = await loadTaxConfiguration(accessToken)
    setCurrent(config)
    setStatus(config.vat_registration_status)
    setMode(config.tax_calculation_mode)
  }
  useEffect(() => {
    let active = true
    void loadTaxConfiguration(accessToken).then(config => {
      if (!active) return
      setCurrent(config)
      setStatus(config.vat_registration_status)
      setMode(config.tax_calculation_mode)
    }).catch(() => { if (active) setError('tax.loadFailed') }).finally(() => { if (active) setLoading(false) })
    return () => { active = false }
  }, [accessToken])

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault()
    setError('')
    setFeedback('')
    setSaving(true)
    try {
      const config = await saveTaxConfiguration(accessToken, {
        vat_registration_status: status,
        tax_calculation_mode: mode,
        reason: reason.trim(),
      })
      setCurrent(config)
      setReason('')
      setFeedback('tax.saved')
      await refresh()
    } catch (caught) {
      if (caught instanceof AuthApiError && caught.status === 422) setError('tax.invalid')
      else setError('tax.saveFailed')
    } finally { setSaving(false) }
  }

  if (loading) return <section className="mt-6 rounded-2xl border border-slate-200 bg-white p-5 text-sm text-slate-500">{t('tax.loading')}</section>
  return (
    <section className="mt-6 space-y-4 rounded-2xl border border-slate-200 bg-white p-5 shadow-sm sm:p-6">
      <header>
        <p className="text-xs font-semibold tracking-[0.16em] text-slate-400">{t('tax.eyebrow')}</p>
        <h2 className="mt-1 text-xl font-semibold text-slate-950">{t('tax.title')}</h2>
        <p className="mt-1 text-sm text-slate-500">{t('tax.description')}</p>
      </header>
      {current && <div className="rounded-lg bg-slate-50 p-4 text-sm">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <span className="font-medium text-slate-700">{t('tax.currentStatus')}</span>
          <span className="rounded-full bg-white px-3 py-1 text-xs font-semibold text-slate-700 ring-1 ring-slate-200">
            {t('tax.statuses.' + current.vat_registration_status)}
          </span>
        </div>
        <p className="mt-2 text-xs text-slate-500">{t('tax.version', { version: current.version })} · {new Date(current.effective_at).toLocaleString(i18n.language === 'th' ? 'th-TH' : 'en-US')}</p>
        <p className="mt-1 text-xs text-slate-500">{current.reason}</p>
      </div>}
      <form onSubmit={submit} className="grid gap-4 sm:grid-cols-2">
        <label className="block text-sm font-medium text-slate-700">
          <span className="mb-1.5 block">{t('tax.registrationStatus')}</span>
          <select value={status} onChange={event => {
            const next = event.target.value as 'not_registered' | 'registered'
            setStatus(next)
            setMode(next === 'registered' ? 'vat_inclusive' : 'not_applicable')
          }} className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2.5">
            <option value="not_registered">{t('tax.statuses.not_registered')}</option>
            <option value="registered">{t('tax.statuses.registered')}</option>
          </select>
        </label>
        <label className="block text-sm font-medium text-slate-700">
          <span className="mb-1.5 block">{t('tax.calculationMode')}</span>
          <select value={mode} disabled={status === 'not_registered'} onChange={event => setMode(event.target.value as typeof mode)} className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2.5 disabled:bg-slate-100 disabled:text-slate-400">
            <option value="not_applicable">{t('tax.modes.not_applicable')}</option>
            <option value="vat_inclusive">{t('tax.modes.vat_inclusive')}</option>
            <option value="vat_exclusive">{t('tax.modes.vat_exclusive')}</option>
          </select>
        </label>
        <label className="block text-sm font-medium text-slate-700 sm:col-span-2">
          <span className="mb-1.5 block">{t('tax.reason')}</span>
          <textarea required minLength={10} maxLength={500} rows={2} value={reason} onChange={event => setReason(event.target.value)} className="w-full rounded-lg border border-slate-300 px-3 py-2.5 font-normal" placeholder={t('tax.reasonPlaceholder')} />
        </label>
        <div className="sm:col-span-2 rounded-lg border border-amber-200 bg-amber-50 px-3 py-2.5 text-xs leading-5 text-amber-800">{t('tax.important')}</div>
        {error && <p role="alert" className="text-sm text-rose-700 sm:col-span-2">{t(error)}</p>}
        {feedback && <p role="status" className="text-sm text-emerald-700 sm:col-span-2">{t(feedback)}</p>}
        <div className="sm:col-span-2">
          <button type="submit" disabled={saving || reason.trim().length < 10 || (status === 'not_registered' && mode !== 'not_applicable')} className="rounded-lg bg-slate-900 px-4 py-2.5 text-sm font-semibold text-white hover:bg-orange-600 disabled:cursor-not-allowed disabled:opacity-50">
            {saving ? t('tax.saving') : t('tax.save')}
          </button>
        </div>
      </form>
    </section>
  )
}
