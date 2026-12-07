import i18n from 'i18next'
import { initReactI18next } from 'react-i18next'
import en from './locales/en'
import th from './locales/th'

export const supportedLanguages = ['en', 'th'] as const
export type AppLanguage = (typeof supportedLanguages)[number]

const LANGUAGE_STORAGE_KEY = 'arttechpos.language'

function getInitialLanguage(): AppLanguage {
  try {
    const savedLanguage = localStorage.getItem(LANGUAGE_STORAGE_KEY)
    return savedLanguage === 'th' ? 'th' : 'en'
  } catch {
    return 'en'
  }
}

void i18n.use(initReactI18next).init({
  resources: {
    en: { translation: en },
    th: { translation: th },
  },
  lng: getInitialLanguage(),
  fallbackLng: 'en',
  supportedLngs: [...supportedLanguages],
  interpolation: { escapeValue: false },
  returnNull: false,
})

i18n.on('languageChanged', (language) => {
  const normalizedLanguage: AppLanguage = language === 'th' ? 'th' : 'en'
  document.documentElement.lang = normalizedLanguage
  try {
    localStorage.setItem(LANGUAGE_STORAGE_KEY, normalizedLanguage)
  } catch {
    // Keep the language switch usable when browser storage is unavailable.
  }
})

export default i18n
