import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { createLocalCustomerDisplayTransport, type CustomerDisplaySnapshot } from './customerDisplayTransport'
import { loadDisplayPromotions, type Promotion } from '../promotions/api'

const emptySnapshot: CustomerDisplaySnapshot = { lines: [], total: 0, currency: 'THB' }

export function CustomerDisplay() {
  const { t, i18n } = useTranslation()
  const [snapshot, setSnapshot] = useState<CustomerDisplaySnapshot>(emptySnapshot)
  const [campaigns, setCampaigns] = useState<Promotion[]>([])

  useEffect(() => {
    let active = true
    void loadDisplayPromotions().then(items => { if (active) setCampaigns(items) }).catch(() => { /* keep the welcome campaign fallback */ })
    return () => { active = false }
  }, [])

  useEffect(() => {
    const transport = createLocalCustomerDisplayTransport()
    const unsubscribe = transport.onSnapshot(setSnapshot)
    transport.requestSnapshot()
    return () => {
      unsubscribe()
      transport.close()
    }
  }, [])

  const money = (value: number) => new Intl.NumberFormat(i18n.language === 'th' ? 'th-TH' : 'en-US', {
    style: 'currency',
    currency: snapshot.currency || 'THB',
    minimumFractionDigits: 2,
  }).format(value)

  const itemCount = snapshot.lines.reduce((sum, line) => sum + Number(line.quantity || 0), 0)

  return (
    <main className="flex h-dvh flex-col overflow-hidden bg-[#f4f6f8] text-slate-900">
      <header className="shrink-0 border-b border-slate-200 bg-white shadow-sm">
        <div className="mx-auto flex max-w-[1600px] items-center justify-between gap-4 px-5 py-4 sm:px-8">
          <div className="flex items-center gap-3">
            <div className="flex h-12 w-12 items-center justify-center rounded-2xl bg-orange-500 text-xl font-black text-white shadow-sm">A</div>
            <div>
              <p className="text-xs font-extrabold tracking-[0.22em] text-orange-600">ARTTECH</p>
              <h1 className="text-lg font-bold tracking-tight sm:text-xl">{t('customerDisplay.title')}</h1>
            </div>
          </div>
          <div className="flex items-center gap-2 rounded-full border border-emerald-200 bg-emerald-50 px-3 py-2 text-xs font-semibold text-emerald-700 sm:px-4 sm:text-sm">
            <span className="h-2 w-2 animate-pulse rounded-full bg-emerald-500" />
            {t('customerDisplay.live')}
          </div>
        </div>
      </header>

      <div className="mx-auto grid min-h-0 w-full max-w-[1600px] flex-1 grid-rows-[minmax(0,1fr)] gap-3 overflow-hidden p-3 sm:gap-4 sm:p-4 lg:grid-cols-[minmax(0,1.7fr)_minmax(300px,0.8fr)] lg:gap-5 lg:p-6">
        <section className="flex min-h-0 flex-col overflow-hidden rounded-3xl border border-slate-200 bg-white shadow-sm">
          <div className="flex items-center justify-between border-b border-slate-100 px-5 py-4 sm:px-7">
            <div>
              <p className="text-xs font-bold uppercase tracking-[0.16em] text-slate-400">{t('customerDisplay.checkoutLabel')}</p>
              <h2 className="mt-1 text-lg font-bold sm:text-xl">{t('customerDisplay.itemsTitle')}</h2>
            </div>
            <span className="rounded-full bg-slate-100 px-3 py-1.5 text-sm font-semibold text-slate-600">
              {t('customerDisplay.itemCount', { count: itemCount })}
            </span>
          </div>

          {snapshot.lines.length || snapshot.cashReceived !== null && snapshot.cashReceived !== undefined ? (
            <>
              <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain px-5 sm:px-7">
                <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 border-b border-slate-100 py-3 text-xs font-bold uppercase tracking-wide text-slate-400 sm:grid-cols-[minmax(0,1fr)_7rem_9rem]">
                  <span>{t('customerDisplay.product')}</span>
                  <span className="text-right">{t('customerDisplay.quantity')}</span>
                  <span className="hidden text-right sm:block">{t('customerDisplay.amount')}</span>
                </div>
                {snapshot.lines.map((line, index) => (
                  <article key={index} className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-4 border-b border-slate-100 py-4 sm:grid-cols-[minmax(0,1fr)_7rem_9rem] sm:py-5">
                    <div className="min-w-0">
                      <h3 className="truncate text-base font-semibold text-slate-800 sm:text-lg">{line.name}</h3>
                      <p className="mt-1 text-sm text-slate-500">{money(line.unitPrice)} / {line.unit}</p>
                    </div>
                    <p className="text-right text-base font-semibold text-slate-600">{line.quantity} <span className="text-xs font-normal text-slate-400">{line.unit}</span></p>
                    <p className="col-span-2 text-right text-lg font-bold text-slate-900 sm:col-span-1">{money(line.lineTotal)}</p>
                  </article>
                ))}
              </div>
              <footer className="border-t border-slate-200 bg-slate-50 px-5 py-5 sm:px-7 sm:py-6">
                <div className="flex items-center justify-between gap-4">
                  <div>
                    <p className="text-sm font-semibold text-slate-500">{t('customerDisplay.total')}</p>
                    <p className="mt-1 text-xs text-slate-400">{t('customerDisplay.totalHint')}</p>
                  </div>
                  <div className="text-right">{(snapshot.discountTotal ?? 0) > 0 && <p className="mb-1 text-sm font-semibold text-emerald-700">{t('customerDisplay.discountApplied')}: −{money(snapshot.discountTotal ?? 0)}</p>}<strong className="text-3xl font-black tracking-tight text-orange-600 sm:text-5xl">{money(snapshot.total)}</strong></div>
                </div>
                {snapshot.cashReceived !== null && snapshot.cashReceived !== undefined && <div className="mt-4 rounded-2xl border border-emerald-200 bg-emerald-50 p-4 sm:p-5"><div className="flex items-center justify-between gap-4 text-sm"><span className="font-semibold text-emerald-800">{t('customerDisplay.cashReceived')}</span><span className="font-bold tabular-nums text-slate-800">{money(snapshot.cashReceived)}</span></div><div className="mt-2 flex items-center justify-between gap-4"><span className="text-base font-bold text-emerald-900">{t('customerDisplay.changeDue')}</span><strong className="text-2xl font-black tabular-nums text-emerald-700 sm:text-3xl">{money(snapshot.changeDue ?? 0)}</strong></div></div>}
                {snapshot.paymentQr && <div className="mt-5 flex flex-col items-center gap-4 rounded-2xl border border-orange-200 bg-white p-4 sm:flex-row sm:items-center sm:p-5">
                  <img src={snapshot.paymentQr.dataUrl} alt={t('customerDisplay.promptpayTitle')} className="h-44 w-44 rounded-lg border border-slate-100 p-1" />
                  <div className="min-w-0 text-center sm:text-left">
                    <h3 className="text-lg font-bold text-slate-900">{t('customerDisplay.promptpayTitle')}</h3>
                    <p className="mt-1 text-sm text-slate-500">{t('customerDisplay.promptpayRecipient')}: <span className="font-semibold text-slate-800">{snapshot.paymentQr.recipientName || '—'}</span></p>
                    <p className="text-sm text-slate-500">{t('customerDisplay.promptpayPhone')}: <span className="font-semibold text-slate-800">{snapshot.paymentQr.phone}</span></p>
                    <p className="mt-2 text-2xl font-black tabular-nums text-orange-600">{money(Number(snapshot.paymentQr.amount))}</p>
                    <p className="mt-1 text-xs leading-5 text-slate-500">{t('customerDisplay.promptpayHint')}</p>
                  </div>
                </div>}
              </footer>
            </>
          ) : (
            <div className="flex flex-1 flex-col items-center justify-center px-6 py-12 text-center">
              <div className="mb-5 flex h-20 w-20 items-center justify-center rounded-3xl bg-orange-50 text-4xl">🛒</div>
              <h2 className="text-2xl font-bold text-slate-800">{t('customerDisplay.welcome')}</h2>
              <p className="mt-3 max-w-md text-base leading-7 text-slate-500">{t('customerDisplay.waiting')}</p>
            </div>
          )}
        </section>

        <aside className="hidden min-h-0 grid-rows-[minmax(0,1fr)_auto_auto] gap-3 overflow-hidden sm:gap-4 lg:grid lg:gap-5">
          <section className="relative flex min-h-0 flex-col justify-between overflow-hidden rounded-3xl bg-gradient-to-br from-orange-500 via-orange-500 to-rose-600 p-4 text-white shadow-lg sm:p-5 lg:p-6">
            <div className="pointer-events-none absolute -right-16 -top-16 h-56 w-56 rounded-full border-[28px] border-white/10" />
            <div className="pointer-events-none absolute -bottom-20 -left-12 h-48 w-48 rounded-full bg-yellow-300/20 blur-2xl" />
            <div className="relative">
              <span className="inline-flex rounded-full bg-white/20 px-3 py-1.5 text-xs font-extrabold tracking-[0.16em]">{t('customerDisplay.promoBadge')}</span>
              <h2 className="mt-6 max-w-sm text-3xl font-black leading-tight sm:text-4xl">{campaigns[0]?.title ?? t('customerDisplay.promoHeadline')}</h2>
              <p className="mt-3 max-w-sm text-sm leading-6 text-white/85 sm:text-base">{campaigns[0]?.description ?? t('customerDisplay.promoDescription')}</p>
              {campaigns[0]?.image_url && <img src={campaigns[0].image_url} alt={campaigns[0].title} className="mt-5 max-h-36 w-full rounded-2xl object-cover" />}
            </div>
            <div className="relative mt-8 flex items-end justify-between gap-3">
              <p className="max-w-[13rem] text-xs font-medium leading-5 text-white/80">{campaigns.length ? campaigns.length + ' ' + (i18n.language === 'th' ? 'แคมเปญที่กำลังแสดง' : 'active campaigns') : t('customerDisplay.promoPlaceholder')}</p>
              <div className="flex h-20 w-20 shrink-0 items-center justify-center rounded-3xl bg-white/15 text-5xl backdrop-blur-sm">🎁</div>
            </div>
          </section>

          <section className="overflow-hidden rounded-3xl border border-slate-200 bg-white p-3 shadow-sm sm:p-4">
            <p className="text-xs font-bold uppercase tracking-[0.16em] text-slate-400">{t('customerDisplay.moreForYou')}</p>
            <div className="mt-4 grid grid-cols-2 gap-3">
              <div className="rounded-2xl bg-amber-50 p-4">
                <span className="text-2xl">✨</span>
                <p className="mt-3 text-sm font-bold text-amber-900">{t('customerDisplay.featureOne')}</p>
              </div>
              <div className="rounded-2xl bg-sky-50 p-4">
                <span className="text-2xl">🧃</span>
                <p className="mt-3 text-sm font-bold text-sky-900">{t('customerDisplay.featureTwo')}</p>
              </div>
            </div>
          </section>

          <p className="px-2 text-center text-xs leading-5 text-slate-400">{t('customerDisplay.footer')}</p>
        </aside>
      </div>
    </main>
  )
}
