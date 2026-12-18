import i18n from 'i18next'
import { useSyncExternalStore } from 'react'
import LanguageDetector from 'i18next-browser-languagedetector'
import { initReactI18next } from 'react-i18next'
import en from '../public/locales/en/translation.json'
import ro from '../public/locales/ro/translation.json'

export const LANGUAGES = ['ro', 'en'] as const
export type Language = (typeof LANGUAGES)[number]

// The JSON files live in public/locales (served as static files too); they are also bundled here
// so that the first paint is already translated and the prerender needs no network.
const instance = i18n.use(initReactI18next)
if (typeof window !== 'undefined') instance.use(LanguageDetector)

void instance.init({
  resources: { ro: { translation: ro }, en: { translation: en } },
  fallbackLng: 'ro',
  supportedLngs: [...LANGUAGES],
  nonExplicitSupportedLngs: true,
  load: 'languageOnly',
  interpolation: { escapeValue: false },
  detection: {
    order: ['localStorage', 'navigator'],
    lookupLocalStorage: 'perampa-lang',
    caches: ['localStorage'],
  },
  react: { useSuspense: false },
})

export function currentLanguage(): Language {
  return i18n.resolvedLanguage === 'en' ? 'en' : 'ro'
}

function subscribe(onChange: () => void) {
  i18n.on('languageChanged', onChange)
  return () => i18n.off('languageChanged', onChange)
}

/**
 * Reactive current language. Reading `i18n.resolvedLanguage` during render is not enough: the i18n instance is a
 * stable object, so React Compiler would memoize the result and the UI would never follow a language change.
 */
export function useLanguage(): Language {
  return useSyncExternalStore(subscribe, currentLanguage, () => 'ro')
}

export default i18n
