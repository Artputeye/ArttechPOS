import type { AppLanguage } from '../i18n'

const localeByLanguage: Record<AppLanguage, string> = {
  en: 'en-GB',
  th: 'th-TH',
}

export function formatNumber(value: number, language: AppLanguage): string {
  return new Intl.NumberFormat(localeByLanguage[language]).format(value)
}

export function formatCurrency(
  value: number,
  language: AppLanguage,
  currency = 'THB',
): string {
  return new Intl.NumberFormat(localeByLanguage[language], {
    style: 'currency',
    currency,
    maximumFractionDigits: 2,
  }).format(value)
}

export function formatDate(value: Date, language: AppLanguage): string {
  return new Intl.DateTimeFormat(localeByLanguage[language], {
    dateStyle: 'medium',
    timeZone: 'Asia/Bangkok',
  }).format(value)
}
