import { useEffect } from 'react'
import { useTranslation } from 'react-i18next'
import i18n, { type AppLanguage } from './i18n'

function App() {
  const { t } = useTranslation()
  const activeLanguage: AppLanguage = i18n.language === 'th' ? 'th' : 'en'

  useEffect(() => {
    document.title = t('app.name')
    document.documentElement.lang = activeLanguage
  }, [activeLanguage, t])

  const changeLanguage = (language: AppLanguage) => {
    void i18n.changeLanguage(language)
  }

  const languageButtonClass = (isActive: boolean) =>
    isActive
      ? 'rounded-md bg-white px-3 py-1.5 text-sm font-medium text-slate-900 shadow-sm ring-1 ring-slate-200'
      : 'rounded-md px-3 py-1.5 text-sm font-medium text-slate-500 transition-colors hover:text-slate-900'

  return (
    <div className="min-h-screen bg-white text-slate-900">
      <header className="border-b border-slate-200">
        <div className="mx-auto flex h-18 max-w-7xl items-center justify-between px-5 sm:px-8">
          <a href="#home" className="text-lg font-bold tracking-[0.16em] text-slate-950">
            ARTTECH<span className="ml-1 font-medium tracking-normal text-slate-400">POS</span>
          </a>

          <div className="flex items-center gap-3">
            <span className="hidden text-xs font-medium text-slate-400 sm:inline">
              {t('app.language')}
            </span>
            <div
              className="inline-flex rounded-lg border border-slate-200 bg-slate-50 p-1"
              role="group"
              aria-label={t('app.language')}
            >
              <button
                type="button"
                onClick={() => changeLanguage('en')}
                aria-pressed={activeLanguage === 'en'}
                className={languageButtonClass(activeLanguage === 'en')}
              >
                EN
              </button>
              <button
                type="button"
                onClick={() => changeLanguage('th')}
                aria-pressed={activeLanguage === 'th'}
                className={languageButtonClass(activeLanguage === 'th')}
              >
                TH
              </button>
            </div>
          </div>
        </div>
      </header>

      <main id="home" className="mx-auto flex min-h-[calc(100vh-4.5rem)] max-w-7xl items-center px-5 py-20 sm:px-8">
        <section className="max-w-2xl">
          <p className="mb-5 text-xs font-semibold tracking-[0.22em] text-slate-400">
            {t('app.eyebrow')}
          </p>
          <h1 className="max-w-xl text-4xl font-semibold leading-tight tracking-tight text-slate-950 sm:text-6xl">
            {t('app.welcome')}
          </h1>
          <p className="mt-6 max-w-lg text-base leading-8 text-slate-500 sm:text-lg">
            {t('app.description')}
          </p>
          <div className="mt-12 border-l-2 border-slate-200 pl-4">
            <p className="text-sm font-medium text-slate-700">{t('app.foundation')}</p>
            <p className="mt-2 text-xs text-slate-400">{t('app.defaultLanguage')}</p>
          </div>
        </section>
      </main>
    </div>
  )
}

export default App
