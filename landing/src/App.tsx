import { useEffect } from 'react'
import { useTranslation } from 'react-i18next'
import { Footer } from '@/components/Footer'
import { LandingPage } from '@/components/LandingPage'
import { LegalPage } from '@/components/LegalPage'
import { TopBar } from '@/components/TopBar'

export type Page = 'home' | 'terms' | 'privacy'

/** Tiny path switch: no router library is needed for three static pages. */
export function resolvePage(pathname: string): Page {
  const p = pathname.replace(/\/+$/, '').toLowerCase()
  if (p === '/terms') return 'terms'
  if (p === '/privacy') return 'privacy'
  return 'home'
}

export default function App({ path }: { path?: string }) {
  const { t, i18n } = useTranslation()
  const page = resolvePage(path ?? window.location.pathname)

  useEffect(() => {
    const lng = i18n.resolvedLanguage === 'en' ? 'en' : 'ro'
    document.documentElement.lang = lng
    document.title = page === 'home' ? t('meta.title') : `${t(`${page}.title`)} – perampa`
    document
      .querySelector('meta[name="description"]')
      ?.setAttribute('content', t('meta.description'))
  }, [page, t, i18n.resolvedLanguage])

  return (
    <div className="relative flex min-h-dvh flex-col">
      <div className="backdrop" aria-hidden />
      <TopBar />
      {page === 'home' ? <LandingPage /> : <LegalPage doc={page} />}
      <Footer />
    </div>
  )
}
