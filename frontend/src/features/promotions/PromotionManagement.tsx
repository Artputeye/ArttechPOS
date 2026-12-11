import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { listPromotions, savePromotion, type Promotion, type PromotionInput } from './api'
import { loadProducts, type ProductRecord } from '../catalogue/api'

type Props = { accessToken: string }
const localDateTime = (date: Date) => {
  const shifted = new Date(date.getTime() - date.getTimezoneOffset() * 60000)
  return shifted.toISOString().slice(0, 16)
}
const initialForm = (): PromotionInput => ({
  promotion_type: 'display', title: '', description: '', image_url: '',
  discount_value: '', minimum_subtotal: '0',
  starts_at: localDateTime(new Date()), ends_at: localDateTime(new Date(Date.now() + 7 * 86400000)),
  product_id: null, buy_quantity: '1', get_quantity: '1',
  priority: 0, is_active: true,
})

export function PromotionManagement({ accessToken }: Props) {
  const { t } = useTranslation()
  const [items, setItems] = useState<Promotion[]>([])
  const [products, setProducts] = useState<ProductRecord[]>([])
  const [form, setForm] = useState<PromotionInput>(initialForm)
  const [editing, setEditing] = useState<string | null>(null)
  const [loading, setLoading] = useState(true)
  const [saving, setSaving] = useState(false)
  const [error, setError] = useState('')
  const [feedback, setFeedback] = useState('')
  const reload = async () => setItems(await listPromotions(accessToken))
  useEffect(() => {
    let active = true
    void Promise.all([listPromotions(accessToken), loadProducts(accessToken)]).then(([value, catalogue]) => { if (active) { setItems(value); setProducts(catalogue.filter(product => product.is_active)) } })
      .catch(() => { if (active) setError('promotions.loadFailed') })
      .finally(() => { if (active) setLoading(false) })
    return () => { active = false }
  }, [accessToken])
  const update = (patch: Partial<PromotionInput>) => setForm(current => ({ ...current, ...patch }))
  const edit = (item: Promotion) => {
    setEditing(item.id)
    setForm({ ...item, starts_at: localDateTime(new Date(item.starts_at)), ends_at: localDateTime(new Date(item.ends_at)) })
    setError('')
    setFeedback('')
  }
  const reset = () => { setEditing(null); setForm(initialForm()) }
  const submit = async (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault()
    setSaving(true); setError(''); setFeedback('')
    try {
      await savePromotion(accessToken, {
        ...form, id: editing ?? undefined,
        starts_at: new Date(form.starts_at).toISOString(),
        ends_at: new Date(form.ends_at).toISOString(),
        discount_value: form.promotion_type === 'display' || form.promotion_type === 'bogo' ? null : form.discount_value,
        product_id: form.promotion_type === 'display' ? null : form.product_id,
        buy_quantity: form.promotion_type === 'bogo' ? form.buy_quantity : null,
        get_quantity: form.promotion_type === 'bogo' ? form.get_quantity : null,
        minimum_subtotal: form.promotion_type === 'display' || form.promotion_type === 'bogo' ? '0' : form.minimum_subtotal,
      })
      await reload()
      setFeedback(t('promotions.saved'))
      reset()
    } catch { setError('promotions.saveFailed') }
    finally { setSaving(false) }
  }
  return (
    <section className="space-y-5">
      <header className="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm sm:p-6">
        <p className="text-xs font-bold tracking-[0.16em] text-orange-600">{t('promotions.eyebrow')}</p>
        <h2 className="mt-1 text-xl font-bold text-slate-900">{t('promotions.title')}</h2>
        <p className="mt-2 text-sm text-slate-500">{t('promotions.description')}</p>
      </header>
      {error && <p role="alert" className="rounded-xl border border-rose-200 bg-rose-50 p-3 text-sm text-rose-700">{t(error)}</p>}
      {feedback && <p role="status" className="rounded-xl border border-emerald-200 bg-emerald-50 p-3 text-sm text-emerald-700">{feedback}</p>}
      <form onSubmit={submit} className="space-y-4 rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
        <div className="flex items-center justify-between gap-3">
          <h3 className="font-semibold text-slate-900">{editing ? t('promotions.edit') : t('promotions.create')}</h3>
          {editing && <button type="button" onClick={reset} className="text-sm font-medium text-orange-600">{t('promotions.cancel')}</button>}
        </div>
        <div className="grid gap-3 sm:grid-cols-2">
          <label className="text-sm font-medium text-slate-700">{t('promotions.type')}
            <select value={form.promotion_type} onChange={e => update({ promotion_type: e.target.value as PromotionInput['promotion_type'] })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2.5">
              <option value="display">{t('promotions.display')}</option>
              <option value="percent">{t('promotions.percent')}</option>
              <option value="fixed">{t('promotions.fixed')}</option>
              <option value="bogo">{t('promotions.bogo')}</option>
            </select>
          </label>
          <label className="text-sm font-medium text-slate-700">{t('promotions.name')}
            <input required maxLength={160} value={form.title} onChange={e => update({ title: e.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2.5" />
          </label>
        </div>
        <label className="block text-sm font-medium text-slate-700">{t('promotions.descriptionField')}
          <textarea rows={2} maxLength={2000} value={form.description ?? ''} onChange={e => update({ description: e.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2.5" />
        </label>
        {form.promotion_type === 'display' ? (
          <label className="block text-sm font-medium text-slate-700">{t('promotions.imageUrl')}
            <input type="url" value={form.image_url ?? ''} onChange={e => update({ image_url: e.target.value })} placeholder="https://…" className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2.5" />
          </label>
        ) : (
          <div className="space-y-3">
            <label className="block text-sm font-medium text-slate-700">{t('promotions.targetProduct')}
              <select required={form.promotion_type === 'bogo'} value={form.product_id ?? ''} onChange={e => update({ product_id: e.target.value || null })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2.5">
                <option value="">{form.promotion_type === 'bogo' ? t('promotions.chooseProduct') : t('promotions.allProducts')}</option>
                {products.map(product => <option key={product.id} value={product.id}>{product.name} ({product.sku}) · {product.base_unit_name}</option>)}
              </select>
            </label>
            {form.promotion_type === 'bogo' ? (
              <div className="grid gap-3 sm:grid-cols-2">
                <label className="text-sm font-medium text-slate-700">{t('promotions.buyQuantity')}
                  <input required type="number" min="1" step="1" max="10000" value={form.buy_quantity ?? '1'} onChange={e => update({ buy_quantity: e.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2.5" />
                </label>
                <label className="text-sm font-medium text-slate-700">{t('promotions.getQuantity')}
                  <input required type="number" min="1" step="1" max="10000" value={form.get_quantity ?? '1'} onChange={e => update({ get_quantity: e.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2.5" />
                </label>
                <p className="text-xs text-slate-500 sm:col-span-2">{t('promotions.bogoUnitHint')}</p>
              </div>
            ) : (
              <div className="grid gap-3 sm:grid-cols-2">
                <label className="text-sm font-medium text-slate-700">{form.promotion_type === 'percent' ? t('promotions.percentValue') : t('promotions.fixedValue')}
                  <input required type="number" min="0.01" max={form.promotion_type === 'percent' ? 100 : undefined} step="0.01" value={form.discount_value ?? ''} onChange={e => update({ discount_value: e.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2.5" />
                </label>
                <label className="text-sm font-medium text-slate-700">{t('promotions.minimumSubtotal')}
                  <input type="number" min="0" step="0.01" value={form.minimum_subtotal} onChange={e => update({ minimum_subtotal: e.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2.5" />
                </label>
              </div>
            )}
          </div>
        )}
        <div className="grid gap-3 sm:grid-cols-2">
          <label className="text-sm font-medium text-slate-700">{t('promotions.startsAt')}
            <input required type="datetime-local" value={form.starts_at} onChange={e => update({ starts_at: e.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2.5" />
          </label>
          <label className="text-sm font-medium text-slate-700">{t('promotions.endsAt')}
            <input required type="datetime-local" value={form.ends_at} onChange={e => update({ ends_at: e.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2.5" />
          </label>
        </div>
        <div className="flex flex-wrap items-center gap-4">
          <label className="text-sm font-medium text-slate-700">{t('promotions.priority')}
            <input type="number" min="-10000" max="10000" value={form.priority} onChange={e => update({ priority: Number(e.target.value) })} className="ml-2 w-24 rounded-lg border border-slate-300 px-3 py-2" />
          </label>
          <label className="flex items-center gap-2 text-sm font-medium text-slate-700"><input type="checkbox" checked={!!form.is_active} onChange={e => update({ is_active: e.target.checked })} />{t('promotions.active')}</label>
        </div>
        <button type="submit" disabled={saving} className="rounded-lg bg-orange-500 px-5 py-2.5 text-sm font-semibold text-white transition hover:bg-orange-600 disabled:opacity-50">{saving ? t('promotions.saving') : t('promotions.save')}</button>
      </form>
      <section className="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
        <h3 className="mb-4 font-semibold text-slate-900">{t('promotions.list')}</h3>
        {loading ? <p className="text-sm text-slate-500">{t('promotions.loading')}</p> : (
          <div className="space-y-3">
            {items.map(item => <article key={item.id} className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-200 p-4">
              <div className="min-w-0">
                <div className="flex flex-wrap items-center gap-2"><h4 className="font-semibold text-slate-900">{item.title}</h4><span className="rounded-full bg-orange-50 px-2 py-1 text-xs font-semibold text-orange-700">{t('promotions.' + item.promotion_type)}</span><span className={'rounded-full px-2 py-1 text-xs font-semibold ' + (item.is_active ? 'bg-emerald-50 text-emerald-700' : 'bg-slate-100 text-slate-500')}>{item.is_active ? t('promotions.active') : t('promotions.inactive')}</span></div>
                <p className="mt-1 text-sm text-slate-500">{item.description || '—'}</p>
                <p className="mt-1 text-xs text-slate-400">{new Date(item.starts_at).toLocaleString()} – {new Date(item.ends_at).toLocaleString()}{item.promotion_type === 'percent' ? ' · ' + item.discount_value + '%' : item.promotion_type === 'fixed' ? ' · ฿' + item.discount_value : item.promotion_type === 'bogo' ? ' · ' + t('promotions.buyGetSummary', { buy: item.buy_quantity, get: item.get_quantity }) : ''}{item.product_id ? ' · ' + (products.find(product => product.id === item.product_id)?.name ?? '') : item.promotion_type === 'percent' || item.promotion_type === 'fixed' ? ' · ' + t('promotions.allProducts') : ''}{item.promotion_type === 'percent' || item.promotion_type === 'fixed' ? ' · ' + t('promotions.minimumSubtotal') + ' ฿' + item.minimum_subtotal : ''}</p>
              </div>
              <button type="button" onClick={() => edit(item)} className="rounded-lg border border-slate-200 px-3 py-2 text-sm font-semibold text-slate-700 hover:border-orange-300 hover:text-orange-700">{t('promotions.edit')}</button>
            </article>)}
            {!items.length && <p className="py-6 text-center text-sm text-slate-500">{t('promotions.empty')}</p>}
          </div>
        )}
      </section>
    </section>
  )
}
