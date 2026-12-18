import { useTranslation } from 'react-i18next'
import { LanguageSwitcher } from '@/components/LanguageSwitcher'
import { Logo } from '@/components/Logo'
import { ThemeSelector } from '@/components/ThemeSelector'

export function TopBar() {
  const { t } = useTranslation()
  return (
    <header className="mx-auto flex w-full max-w-6xl items-center justify-between gap-3 px-5 py-4 sm:px-8">
      <a href="/" aria-label={t('nav.home')} className="flex items-center gap-2.5 rounded-md">
        <Logo className="size-8 drop-shadow-sm" />
        <span className="text-xl font-bold tracking-tight">perampa</span>
      </a>
      <div className="flex items-center gap-2">
        <LanguageSwitcher />
        <ThemeSelector />
      </div>
    </header>
  )
}
