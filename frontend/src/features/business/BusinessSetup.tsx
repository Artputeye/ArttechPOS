import { useEffect, useState, type FormEvent } from 'react'
import { useTranslation } from 'react-i18next'
import {
  loadBusinessSetup,
  saveBusinessSetup,
  type BusinessSetupPayload,
} from './api'

interface Props {
  accessToken: string
  canUpdate: boolean
}

const emptyForm: BusinessSetupPayload = {
  business: {
    legal_name: '', trade_name: '', tax_id: '', head_office_code: '',
    address_line: '', subdistrict: '', district: '', province: '',
    postal_code: '', phone: '', email: '', promptpay_phone: '', vat_registered: false,
  },
  branch: {
    branch_code: '', name: '', is_head_office: true, address_line: '',
    subdistrict: '', district: '', province: '', postal_code: '',
    phone: '', email: '',
  },
}

export function BusinessSetup({ accessToken, canUpdate }: Props) {
  const { t } = useTranslation()
  const [form, setForm] = useState<BusinessSetupPayload>(emptyForm)
  const [loading, setLoading] = useState(true)
  const [saving, setSaving] = useState(false)
  const [error, setError] = useState('')
  const [feedback, setFeedback] = useState('')
  const [configured, setConfigured] = useState(false)

  useEffect(() => {
    let cancelled = false
    void loadBusinessSetup(accessToken)
      .then((data) => {
        if (cancelled) return
        setConfigured(data.configured)
        setForm({
          business: data.business ? {
            legal_name: data.business.legal_name,
            trade_name: data.business.trade_name ?? '',
            tax_id: data.business.tax_id,
            head_office_code: data.business.head_office_code ?? '',
            address_line: data.business.address_line,
            subdistrict: data.business.subdistrict ?? '',
            district: data.business.district ?? '',
            province: data.business.province ?? '',
            postal_code: data.business.postal_code ?? '',
            phone: data.business.phone ?? '',
            email: data.business.email ?? '',
            promptpay_phone: data.business.promptpay_phone ?? '',
            vat_registered: data.business.vat_registered,
          } : emptyForm.business,
          branch: data.branch ? {
            branch_code: data.branch.branch_code,
            name: data.branch.name,
            is_head_office: data.branch.is_head_office,
            address_line: data.branch.address_line ?? '',
            subdistrict: data.branch.subdistrict ?? '',
            district: data.branch.district ?? '',
            province: data.branch.province ?? '',
            postal_code: data.branch.postal_code ?? '',
            phone: data.branch.phone ?? '',
            email: data.branch.email ?? '',
          } : emptyForm.branch,
        })
      })
      .catch((cause: unknown) => {
        if (!cancelled) setError(cause instanceof Error ? cause.message : t('business.loadFailed'))
      })
      .finally(() => { if (!cancelled) setLoading(false) })
    return () => { cancelled = true }
  }, [accessToken, t])

  const setBusiness = (field: keyof BusinessSetupPayload['business'], value: string | boolean) => {
    setForm((current) => ({ ...current, business: { ...current.business, [field]: value } }))
  }
  const setBranch = (field: keyof BusinessSetupPayload['branch'], value: string | boolean) => {
    setForm((current) => ({ ...current, branch: { ...current.branch, [field]: value } }))
  }

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    setSaving(true)
    setError('')
    setFeedback('')
    try {
      const saved = await saveBusinessSetup(accessToken, { ...form, business: { ...form.business, tax_id: form.business.tax_id.replace(/[\\s-]/g, ''), vat_registered: false } })
      setConfigured(saved.configured)
      setFeedback(t('business.saved'))
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : t('business.saveFailed'))
    } finally {
      setSaving(false)
    }
  }

  const inputClass = 'mt-1 w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900 outline-none transition focus:border-slate-500 focus:ring-2 focus:ring-slate-200 disabled:bg-slate-100'
  const labelClass = 'block text-xs font-medium text-slate-600'

  return (
    <section className="mt-6 rounded-2xl border border-slate-200 bg-white p-5 shadow-sm sm:p-6">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <p className="text-xs font-semibold uppercase tracking-[0.16em] text-slate-500">{t('business.eyebrow')}</p>
          <h2 className="mt-1 text-lg font-semibold text-slate-900">{t('business.title')}</h2>
          <p className="mt-1 max-w-2xl text-sm leading-6 text-slate-500">{t('business.description')}</p>
        </div>
        <span className={'rounded-full px-3 py-1 text-xs font-medium ' + (configured ? 'bg-emerald-50 text-emerald-700' : 'bg-amber-50 text-amber-700')}>
          {configured ? t('business.configured') : t('business.setupRequired')}
        </span>
      </div>

      {loading ? (
        <p className="mt-5 text-sm text-slate-500">{t('business.loading')}</p>
      ) : (
        <form className="mt-5 space-y-6" onSubmit={handleSubmit}>
          <fieldset disabled={!canUpdate || saving} className="space-y-6 disabled:opacity-80">
            <div>
              <h3 className="text-sm font-semibold text-slate-800">{t('business.legalSection')}</h3>
              <div className="mt-3 grid gap-4 sm:grid-cols-2">
                <label className={labelClass}>{t('business.legalName')}<input className={inputClass} required maxLength={250} value={form.business.legal_name} onChange={(e) => setBusiness('legal_name', e.target.value)} /></label>
                <label className={labelClass}>{t('business.tradeName')}<input className={inputClass} maxLength={250} value={form.business.trade_name} onChange={(e) => setBusiness('trade_name', e.target.value)} /></label>
                <label className={labelClass}>{t('business.taxId')}<input className={inputClass} required inputMode="numeric" pattern="[0-9 -]{13,17}" maxLength={17} value={form.business.tax_id} onChange={(e) => setBusiness('tax_id', e.target.value)} /></label>
                <label className={labelClass}>{t('business.headOfficeCode')}<input className={inputClass} maxLength={10} value={form.business.head_office_code} onChange={(e) => setBusiness('head_office_code', e.target.value)} /></label>
                <label className={labelClass}>{t('business.email')}<input className={inputClass} type="email" maxLength={254} value={form.business.email} onChange={(e) => setBusiness('email', e.target.value)} /></label>
                <label className={labelClass}>{t('business.phone')}<input className={inputClass} maxLength={50} value={form.business.phone} onChange={(e) => setBusiness('phone', e.target.value)} /></label>
                <label className={labelClass}>{t('business.promptpayPhone')}<input className={inputClass} inputMode="tel" autoComplete="tel" placeholder="08X-XXX-XXXX" pattern="0[689][0-9 -]{8,12}" maxLength={17} value={form.business.promptpay_phone} onChange={(e) => setBusiness('promptpay_phone', e.target.value)} /><span className="mt-1 block text-xs font-normal text-slate-500">{t('business.promptpayPhoneHint')}</span></label>
              </div>
            </div>

            <div>
              <h3 className="text-sm font-semibold text-slate-800">{t('business.businessAddress')}</h3>
              <div className="mt-3 grid gap-4 sm:grid-cols-2">
                <label className={labelClass + ' sm:col-span-2'}>{t('business.addressLine')}<textarea className={inputClass} required rows={2} maxLength={4000} value={form.business.address_line} onChange={(e) => setBusiness('address_line', e.target.value)} /></label>
                <label className={labelClass}>{t('business.subdistrict')}<input className={inputClass} value={form.business.subdistrict} onChange={(e) => setBusiness('subdistrict', e.target.value)} /></label>
                <label className={labelClass}>{t('business.district')}<input className={inputClass} value={form.business.district} onChange={(e) => setBusiness('district', e.target.value)} /></label>
                <label className={labelClass}>{t('business.province')}<input className={inputClass} value={form.business.province} onChange={(e) => setBusiness('province', e.target.value)} /></label>
                <label className={labelClass}>{t('business.postalCode')}<input className={inputClass} maxLength={10} value={form.business.postal_code} onChange={(e) => setBusiness('postal_code', e.target.value)} /></label>
              </div>
            </div>

            <div>
              <h3 className="text-sm font-semibold text-slate-800">{t('business.branchSection')}</h3>
              <div className="mt-3 grid gap-4 sm:grid-cols-2">
                <label className={labelClass}>{t('business.branchCode')}<input className={inputClass} required maxLength={20} value={form.branch.branch_code} onChange={(e) => setBranch('branch_code', e.target.value)} /></label>
                <label className={labelClass}>{t('business.branchName')}<input className={inputClass} required maxLength={200} value={form.branch.name} onChange={(e) => setBranch('name', e.target.value)} /></label>
                <label className="flex items-center gap-2 text-sm text-slate-700 sm:col-span-2">
                  <input type="checkbox" checked={form.branch.is_head_office} onChange={(e) => setBranch('is_head_office', e.target.checked)} className="h-4 w-4 rounded border-slate-300" />
                  {t('business.isHeadOffice')}
                </label>
              </div>
              <p className="mt-2 text-xs leading-5 text-slate-500">{t('business.branchAddressNote')}</p>
              <div className="mt-3 grid gap-4 sm:grid-cols-2">
                <label className={labelClass + ' sm:col-span-2'}>{t('business.branchAddress')}<textarea className={inputClass} rows={2} maxLength={4000} value={form.branch.address_line} onChange={(e) => setBranch('address_line', e.target.value)} /></label>
                <label className={labelClass}>{t('business.subdistrict')}<input className={inputClass} value={form.branch.subdistrict} onChange={(e) => setBranch('subdistrict', e.target.value)} /></label>
                <label className={labelClass}>{t('business.district')}<input className={inputClass} value={form.branch.district} onChange={(e) => setBranch('district', e.target.value)} /></label>
                <label className={labelClass}>{t('business.province')}<input className={inputClass} value={form.branch.province} onChange={(e) => setBranch('province', e.target.value)} /></label>
                <label className={labelClass}>{t('business.postalCode')}<input className={inputClass} maxLength={10} value={form.branch.postal_code} onChange={(e) => setBranch('postal_code', e.target.value)} /></label>
                <label className={labelClass}>{t('business.phone')}<input className={inputClass} maxLength={50} value={form.branch.phone} onChange={(e) => setBranch('phone', e.target.value)} /></label>
                <label className={labelClass}>{t('business.email')}<input className={inputClass} type="email" maxLength={254} value={form.branch.email} onChange={(e) => setBranch('email', e.target.value)} /></label>
              </div>
            </div>
          </fieldset>

          {error && <p role="alert" className="rounded-lg bg-rose-50 px-3 py-2 text-sm text-rose-700">{error}</p>}
          {feedback && <p role="status" className="rounded-lg bg-emerald-50 px-3 py-2 text-sm text-emerald-700">{feedback}</p>}
          <div className="flex flex-wrap items-center justify-between gap-3 border-t border-slate-100 pt-4">
            <p className="text-xs text-slate-500">{t('business.currencyNote')}</p>
            {canUpdate && <button type="submit" disabled={saving} className="rounded-lg bg-slate-900 px-4 py-2.5 text-sm font-medium text-white transition hover:bg-orange-600 disabled:opacity-50">{saving ? t('business.saving') : t('business.save')}</button>}
          </div>
        </form>
      )}
    </section>
  )
}
