import { ArrowLeft } from 'lucide-react'
import { useTranslation } from 'react-i18next'

type Section = { title: string; body: string[] }

const LEGAL_NAME = 'perampa.alin.qoffice.ro'
const FALLBACK_HOST = 'perampa.alin.qoffice.ro'

// The contact address follows the host the page is served from (prerendering has no window).
function fill(text: string): string {
  const host = typeof window !== 'undefined' ? window.location.hostname : FALLBACK_HOST
  return text.replaceAll('{{name}}', LEGAL_NAME).replaceAll('{{email}}', `contact@${host}`)
}

export function LegalPage({ doc }: { doc: 'terms' | 'privacy' }) {
  const { t } = useTranslation()
  const sections = t(`${doc}.sections`, { returnObjects: true }) as Section[]
  return (
    <main className="mx-auto w-full max-w-3xl flex-1 px-5 py-6 sm:px-8">
      <a href="/" className="rise mb-6 inline-flex items-center gap-1.5 text-sm text-muted-foreground underline-offset-4 hover:text-foreground hover:underline">
        <ArrowLeft className="size-4" aria-hidden />
        {t('legal.back')}
      </a>
      <article className="rise" style={{ '--i': 1 } as React.CSSProperties}>
        <h1 className="text-balance text-3xl font-extrabold tracking-tight sm:text-4xl">{t(`${doc}.title`)}</h1>
        <p className="mt-2 text-sm text-muted-foreground">{t(`${doc}.updated`)}</p>
                <div className="mt-8 flex flex-col gap-7">
          {sections.map((s) => (
            <section key={s.title}>
              <h2 className="mb-2 text-lg font-bold tracking-tight">{s.title}</h2>
              {s.body.map((p, i) => (
                <p key={i} className="mb-2 leading-relaxed text-muted-foreground">{fill(p)}</p>
              ))}
            </section>
          ))}
        </div>
      </article>
    </main>
  )
}
