import { useEffect, useState, type FormEvent } from 'react'
import { useTranslation } from 'react-i18next'
import { createCategory, createProduct, createUnit, loadCategories, loadProducts, loadUnits, updateProduct, uploadProductImage, type CategoryRecord, type ProductRecord, type UnitRecord } from './api'

interface Props { accessToken: string; canManage: boolean }
export function CatalogueManagement({ accessToken, canManage }: Props) {
  const { t } = useTranslation()
  const [categories, setCategories] = useState<CategoryRecord[]>([])
  const [units, setUnits] = useState<UnitRecord[]>([])
  const [products, setProducts] = useState<ProductRecord[]>([])
  const [loading, setLoading] = useState(true)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [feedback, setFeedback] = useState('')
  const [categoryCode, setCategoryCode] = useState('')
  const [categoryName, setCategoryName] = useState('')
  const [unitCode, setUnitCode] = useState('')
  const [unitName, setUnitName] = useState('')
  const [precision, setPrecision] = useState('0')
  const [sku, setSku] = useState('')
  const [name, setName] = useState('')
  const [categoryId, setCategoryId] = useState('')
  const [baseUnitId, setBaseUnitId] = useState('')
  const [basePrice, setBasePrice] = useState('0')
  const [costPrice, setCostPrice] = useState('0')
  const [barcode, setBarcode] = useState('')
  const [alternateUnitId, setAlternateUnitId] = useState('')
  const [factor, setFactor] = useState('24')
  const [alternatePrice, setAlternatePrice] = useState('0')
  const [productImage, setProductImage] = useState<File | null>(null)
  const [uploadingProductId, setUploadingProductId] = useState<string | null>(null)
  const [editingProduct, setEditingProduct] = useState<ProductRecord | null>(null)
  const [editSku, setEditSku] = useState('')
  const [editName, setEditName] = useState('')
  const [editCategoryId, setEditCategoryId] = useState('')
  const [editCostPrice, setEditCostPrice] = useState('0')
  const [editBasePrice, setEditBasePrice] = useState('0')

  async function refresh() {
    const [c, u, p] = await Promise.all([loadCategories(accessToken), loadUnits(accessToken), loadProducts(accessToken)])
    setCategories(c); setUnits(u); setProducts(p)
    setBaseUnitId((current) => current || u.find((item) => item.is_active)?.id || '')
  }
  useEffect(() => {
    let active = true
    void Promise.all([loadCategories(accessToken), loadUnits(accessToken), loadProducts(accessToken)])
      .then(([c, u, p]) => { if (active) { setCategories(c); setUnits(u); setProducts(p); setBaseUnitId((current) => current || u.find((item) => item.is_active)?.id || '') } })
      .catch((e: unknown) => { if (active) setError(e instanceof Error ? e.message : t('catalogue.loadFailed')) })
      .finally(() => { if (active) setLoading(false) })
    return () => { active = false }
  }, [accessToken, t])

  function beginEdit(product: ProductRecord) {
    setEditingProduct(product)
    setEditSku(product.sku)
    setEditName(product.name)
    setEditCategoryId(product.category_id ?? '')
    setEditCostPrice(product.cost_price)
    setEditBasePrice(product.base_price)
    setError(''); setFeedback('')
  }

  async function saveProductEdit(event: FormEvent<HTMLFormElement>) {
    await run(event, async () => {
      if (!editingProduct) return
      await updateProduct(accessToken, editingProduct.id, {
        category_id: editCategoryId || null,
        sku: editSku.trim(),
        name: editName.trim(),
        description: editingProduct.description,
        cost_price: editCostPrice,
        base_price: editBasePrice,
      })
      setEditingProduct(null)
      await refresh()
      setFeedback(t('catalogue.productUpdated'))
    })
  }

  async function uploadImageForProduct(productId: string, file: File) {
    setUploadingProductId(productId); setError(''); setFeedback('')
    try { await uploadProductImage(accessToken, productId, file); await refresh(); setFeedback(t('catalogue.imageUploaded')) }
    catch (e) { setError(e instanceof Error ? e.message : t('catalogue.imageUploadFailed')) }
    finally { setUploadingProductId(null) }
  }

  async function run(event: FormEvent<HTMLFormElement>, action: () => Promise<void>) {
    event.preventDefault(); setBusy(true); setError(''); setFeedback('')
    try { await action() } catch (e) { setError(e instanceof Error ? e.message : t('catalogue.saveFailed')) }
    finally { setBusy(false) }
  }
  const input = 'mt-1 w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900 outline-none focus:border-slate-500 focus:ring-2 focus:ring-slate-200'
  const label = 'block text-xs font-medium text-slate-600'
  const button = 'rounded-lg bg-slate-900 px-3 py-2 text-sm font-medium text-white hover:bg-orange-600 disabled:opacity-50'

  return <section className="mt-6 rounded-2xl border border-slate-200 bg-white p-5 shadow-sm sm:p-6">
    <div className="flex flex-wrap items-start justify-between gap-3">
      <div><p className="text-xs font-semibold uppercase tracking-[0.16em] text-slate-500">{t('catalogue.eyebrow')}</p><h2 className="mt-1 text-lg font-semibold text-slate-900">{t('catalogue.title')}</h2><p className="mt-1 text-sm text-slate-500">{t('catalogue.description')}</p></div>
      <span className="rounded-full bg-slate-100 px-3 py-1 text-xs text-slate-600">{products.length} {t('catalogue.productsCount')}</span>
    </div>
    {loading ? <p className="mt-5 text-sm text-slate-500">{t('catalogue.loading')}</p> : <>
      {canManage && <div className="mt-5 grid gap-4 lg:grid-cols-2">
        <form className="rounded-lg border border-slate-200 p-4" onSubmit={(e) => void run(e, async () => { await createCategory(accessToken, { code: categoryCode.trim() || null, name: categoryName.trim(), parent_id: null }); setCategoryCode(''); setCategoryName(''); await refresh(); setFeedback(t('catalogue.categoryCreated')) })}>
          <h3 className="text-sm font-semibold text-slate-800">{t('catalogue.addCategory')}</h3><div className="mt-3 grid gap-3 sm:grid-cols-[1fr_2fr_auto]">
            <label className={label}>{t('catalogue.code')}<input className={input} value={categoryCode} onChange={(e) => setCategoryCode(e.target.value)} maxLength={60}/></label>
            <label className={label}>{t('catalogue.categoryName')}<input className={input} required value={categoryName} onChange={(e) => setCategoryName(e.target.value)} maxLength={160}/></label>
            <div className="flex items-end"><button className={button} disabled={busy}>{t('catalogue.add')}</button></div>
          </div>
        </form>
        <form className="rounded-lg border border-slate-200 p-4" onSubmit={(e) => void run(e, async () => { await createUnit(accessToken, { code: unitCode.trim().toUpperCase(), name: unitName.trim(), decimal_places: Number(precision), sort_order: units.length * 10 + 10 }); setUnitCode(''); setUnitName(''); await refresh(); setFeedback(t('catalogue.unitCreated')) })}>
          <h3 className="text-sm font-semibold text-slate-800">{t('catalogue.addUnit')}</h3><div className="mt-3 grid gap-3 sm:grid-cols-[1fr_1fr_80px_auto]">
            <label className={label}>{t('catalogue.code')}<input className={input} required value={unitCode} onChange={(e) => setUnitCode(e.target.value)} maxLength={30}/></label>
            <label className={label}>{t('catalogue.unitName')}<input className={input} required value={unitName} onChange={(e) => setUnitName(e.target.value)} maxLength={80}/></label>
            <label className={label}>{t('catalogue.precision')}<select className={input} value={precision} onChange={(e) => setPrecision(e.target.value)}>{[0,1,2,3,4].map((n) => <option key={n}>{n}</option>)}</select></label>
            <div className="flex items-end"><button className={button} disabled={busy}>{t('catalogue.add')}</button></div>
          </div>
        </form>
      </div>}
      {canManage && <form className="mt-4 rounded-lg border border-slate-200 p-4" onSubmit={(e) => void run(e, async () => {
        const product = await createProduct(accessToken, { category_id: categoryId || null, sku: sku.trim(), name: name.trim(), description: null, product_type: 'stock', base_unit_id: baseUnitId, cost_price: costPrice, base_price: basePrice, track_stock: true, barcode: barcode.trim() || null, units: alternateUnitId && alternateUnitId !== baseUnitId ? [{ unit_id: alternateUnitId, conversion_factor: factor, can_purchase: true, can_sell: true, price: alternatePrice }] : [] })
        let imageSaved = true
        if (productImage) { try { await uploadProductImage(accessToken, product.id, productImage) } catch { imageSaved = false } }
        setSku(''); setName(''); setBarcode(''); setAlternateUnitId(''); setProductImage(null); await refresh(); setFeedback(t(imageSaved ? 'catalogue.productCreated' : 'catalogue.productCreatedImageFailed'))
      })}>
        <h3 className="text-sm font-semibold text-slate-800">{t('catalogue.addProduct')}</h3>
        <div className="mt-3 grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
          <label className={label}>{t('catalogue.sku')}<input className={input} required value={sku} onChange={(e) => setSku(e.target.value)} maxLength={80}/></label>
          <label className={label}>{t('catalogue.productName')}<input className={input} required value={name} onChange={(e) => setName(e.target.value)} maxLength={250}/></label>
          <label className={label}>{t('catalogue.category')}<select className={input} value={categoryId} onChange={(e) => setCategoryId(e.target.value)}><option value="">{t('catalogue.noCategory')}</option>{categories.filter((x) => x.is_active).map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}</select></label>
          <label className={label}>{t('catalogue.baseUnit')}<select className={input} required value={baseUnitId} onChange={(e) => setBaseUnitId(e.target.value)}>{units.filter((x) => x.is_active).map((x) => <option key={x.id} value={x.id}>{x.name} ({x.code})</option>)}</select></label>
          <label className={label}>{t('catalogue.basePrice')}<input className={input} required inputMode="decimal" value={basePrice} onChange={(e) => setBasePrice(e.target.value)}/></label>
          <label className={label}>{t('catalogue.costPrice')}<input className={input} required inputMode="decimal" value={costPrice} onChange={(e) => setCostPrice(e.target.value)}/></label>
          <label className={label}>{t('catalogue.barcode')}<input className={input} value={barcode} onChange={(e) => setBarcode(e.target.value)} maxLength={100}/></label>
          <label className={label}>{t('catalogue.productImage')}<input className={input} type="file" accept="image/jpeg,image/png,image/webp" onChange={(e) => setProductImage(e.target.files?.[0] ?? null)}/><span className="mt-1 block text-[11px] font-normal text-slate-500">{t('catalogue.imageHint')}</span>{productImage && <span className="mt-1 block truncate text-[11px] text-orange-700">{productImage.name}</span>}</label>
        </div>
        <div className="mt-4 border-t border-slate-100 pt-4"><p className="text-xs font-semibold text-slate-600">{t('catalogue.alternateUnitOptional')}</p>
          <div className="mt-3 grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
            <label className={label}>{t('catalogue.alternateUnit')}<select className={input} value={alternateUnitId} onChange={(e) => setAlternateUnitId(e.target.value)}><option value="">{t('catalogue.noAlternateUnit')}</option>{units.filter((x) => x.is_active && x.id !== baseUnitId).map((x) => <option key={x.id} value={x.id}>{x.name} ({x.code})</option>)}</select></label>
            <label className={label}>{t('catalogue.conversionFactor')}<input className={input} inputMode="decimal" disabled={!alternateUnitId} value={factor} onChange={(e) => setFactor(e.target.value)}/></label>
            <label className={label}>{t('catalogue.alternatePrice')}<input className={input} inputMode="decimal" disabled={!alternateUnitId} value={alternatePrice} onChange={(e) => setAlternatePrice(e.target.value)}/></label>
            <p className="self-end text-xs leading-5 text-slate-500">{t('catalogue.conversionHelp')}</p>
          </div>
        </div>
        <div className="mt-4 flex justify-end"><button className={button} disabled={busy || !baseUnitId}>{t('catalogue.createProduct')}</button></div>
      </form>}
      {error && <p role="alert" className="mt-4 rounded-lg bg-rose-50 px-3 py-2 text-sm text-rose-700">{error}</p>}
      {feedback && <p role="status" className="mt-4 rounded-lg bg-emerald-50 px-3 py-2 text-sm text-emerald-700">{feedback}</p>}
      <div className="mt-5 overflow-x-auto"><table className="w-full min-w-[780px] text-left text-sm">
        <thead><tr className="border-b border-slate-200 text-xs text-slate-500"><th className="py-2 pr-3">{t('catalogue.productImage')}</th><th className="py-2 pr-3">{t('catalogue.sku')}</th><th className="py-2 pr-3">{t('catalogue.productName')}</th><th className="py-2 pr-3">{t('catalogue.baseUnit')}</th><th className="py-2 pr-3 text-right">{t('catalogue.onHand')}</th><th className="py-2">{t('catalogue.status')}</th><th className="py-2 text-right">{t('catalogue.edit')}</th></tr></thead>
        <tbody>{products.map((p) => <><tr key={p.id} className="border-b border-slate-100"><td className="py-2 pr-3"><div className="flex items-center gap-2">{p.image_url ? <img src={p.image_url} alt={p.name} className="h-12 w-12 rounded-lg object-cover" /> : <span className="flex h-12 w-12 items-center justify-center rounded-lg bg-slate-100 text-xs text-slate-400">—</span>}<label className="cursor-pointer text-[11px] font-semibold text-orange-700 hover:underline">{uploadingProductId === p.id ? t('catalogue.uploading') : t('catalogue.changeImage')}<input type="file" accept="image/jpeg,image/png,image/webp" className="sr-only" disabled={!!uploadingProductId || busy} onChange={e => { const file = e.target.files?.[0]; if (file) void uploadImageForProduct(p.id, file); e.currentTarget.value = '' }} /></label></div></td><td className="py-3 pr-3 font-mono text-xs">{p.sku}</td><td className="py-3 pr-3 font-medium text-slate-800">{p.name}</td><td className="py-3 pr-3">{p.base_unit_name}</td><td className="py-3 pr-3 text-right tabular-nums">{p.quantity_on_hand}</td><td className="py-3">{p.is_active ? t('catalogue.active') : t('catalogue.inactive')}</td><td className="py-3 text-right">{canManage && <button type="button" className="rounded-lg border border-slate-200 px-3 py-1.5 text-xs font-semibold text-slate-700 hover:border-orange-300 hover:text-orange-700" onClick={() => beginEdit(p)}>{t('catalogue.edit')}</button>}</td></tr>{editingProduct?.id === p.id && <tr className="border-b border-orange-100 bg-orange-50/40"><td colSpan={7} className="p-4"><form className="grid gap-3 sm:grid-cols-2 lg:grid-cols-5" onSubmit={(e) => void saveProductEdit(e)}><label className={label}>{t('catalogue.sku')}<input className={input} required value={editSku} onChange={(e) => setEditSku(e.target.value)} maxLength={80}/></label><label className={label}>{t('catalogue.productName')}<input className={input} required value={editName} onChange={(e) => setEditName(e.target.value)} maxLength={250}/></label><label className={label}>{t('catalogue.category')}<select className={input} value={editCategoryId} onChange={(e) => setEditCategoryId(e.target.value)}><option value="">{t('catalogue.noCategory')}</option>{categories.filter((x) => x.is_active).map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}</select></label><label className={label}>{t('catalogue.costPrice')}<input className={input} required inputMode="decimal" value={editCostPrice} onChange={(e) => setEditCostPrice(e.target.value)}/></label><label className={label}>{t('catalogue.basePrice')}<input className={input} required inputMode="decimal" value={editBasePrice} onChange={(e) => setEditBasePrice(e.target.value)}/></label><div className="flex items-end gap-2 sm:col-span-2 lg:col-span-5"><button className={button} disabled={busy}>{t('catalogue.saveChanges')}</button><button type="button" className="rounded-lg border border-slate-300 px-3 py-2 text-sm font-medium text-slate-700" disabled={busy} onClick={() => setEditingProduct(null)}>{t('catalogue.cancel')}</button></div></form></td></tr>}</> )}</tbody>
      </table>{products.length === 0 && <p className="py-6 text-center text-sm text-slate-500">{t('catalogue.empty')}</p>}</div>
    </>}
  </section>
}
