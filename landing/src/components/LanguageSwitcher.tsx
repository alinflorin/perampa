import { useTranslation } from 'react-i18next'
import { Segmented } from '@/components/Segmented'
import { LANGUAGES, useLanguage, type Language } from '@/i18n'

export function LanguageSwitcher() {
  const { t, i18n } = useTranslation()
  const language = useLanguage()
  return (
    <Segmented<Language>
      label={t('nav.language')}
      value={language}
      onChange={(lng) => void i18n.changeLanguage(lng)}
      options={LANGUAGES.map((value) => ({
        value,
        label: t(`nav.languages.${value}`),
        content: <span aria-hidden>{value.toUpperCase()}</span>,
      }))}
    />
  )
}
