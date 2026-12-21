import { useTranslation } from 'react-i18next'
import { CopyField } from '@/components/CopyField'
import { PhoneDemo } from '@/components/PhoneDemo'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { getBaseUrl } from '@/lib/base-url'

const AGENTS = ['gemini', 'chatgpt', 'claude', 'muse'] as const

export function LandingPage() {
  const { t } = useTranslation()
  const url = getBaseUrl()

  return (
    <main className="mx-auto grid w-full max-w-7xl flex-1 grid-cols-[minmax(0,1fr)] content-center gap-x-10 gap-y-8 px-5 py-6 sm:px-8 lg:grid-cols-[minmax(0,1fr)_auto] lg:items-start xl:grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] xl:gap-y-6">
      <section className="rise flex flex-col justify-center gap-5 lg:col-start-1 lg:row-start-1 xl:self-center" style={{ '--i': 0 } as React.CSSProperties}>
        <p className="inline-flex w-fit items-center gap-2 rounded-full border bg-card px-3 py-1 text-xs font-semibold uppercase tracking-wider text-accent-text">
          <span className="relative flex size-2">
            <span className="ping-soft absolute inset-0 rounded-full bg-primary" />
            <span className="relative size-2 rounded-full bg-primary" />
          </span>
          {t('hero.eyebrow')}
        </p>
        <h1 className="text-balance text-4xl font-extrabold leading-[1.02] tracking-tight sm:text-5xl lg:text-[3.4rem]">
          {t('hero.title')}
        </h1>
        <p className="max-w-xl text-pretty text-base leading-relaxed text-muted-foreground sm:text-lg">
          {t('hero.subtitle')}
        </p>
        <div className="flex flex-col gap-2">
          <span className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">{t('hero.urlLabel')}</span>
          <CopyField value={url} what={t('copy.whatUrl')} className="border-primary/50 bg-card py-2.5 text-base" />
        </div>
      </section>

      <div className="rise lg:sticky lg:top-6 lg:col-start-2 lg:row-span-4 lg:row-start-1 xl:static xl:row-span-2 xl:self-center" style={{ '--i': 1 } as React.CSSProperties}>
        <PhoneDemo />
      </div>

      <section
        id="install"
        aria-label={t('tabs.title')}
        className="rise scroll-mt-4 lg:col-start-1 lg:row-start-2 xl:col-start-3 xl:row-start-1 xl:self-center rounded-lg border bg-card p-4 shadow-[0_20px_60px_-30px_var(--glow)] backdrop-blur sm:p-5"
        style={{ '--i': 2 } as React.CSSProperties}
      >
        <h2 className="mb-3 text-lg font-bold tracking-tight">{t('tabs.title')}</h2>
        <Tabs defaultValue="claude">
          <TabsList aria-label={t('tabs.label')}>
            {AGENTS.map((a) => (
              <TabsTrigger key={a} value={a}>
                {t(`tabs.${a}.name`)}
              </TabsTrigger>
            ))}
          </TabsList>
          {AGENTS.map((a) => (
            <TabsContent key={a} value={a} className="min-h-40">
              <ol className="flex flex-col gap-3">
                {(t(`tabs.${a}.steps`, { returnObjects: true }) as string[]).map((step, i) => (
                  <li key={i} className="flex gap-3 text-sm leading-relaxed">
                    <span className="mt-0.5 flex size-6 shrink-0 items-center justify-center rounded-full bg-primary/20 font-mono text-xs font-bold text-accent-text">
                      {i + 1}
                    </span>
                    <span>{step}</span>
                  </li>
                ))}
              </ol>
            </TabsContent>
          ))}
        </Tabs>
      </section>

      <section className="rise flex flex-col gap-2 lg:col-start-1 lg:row-start-3 xl:row-start-2" style={{ '--i': 3 } as React.CSSProperties}>
        <h2 className="text-base font-bold tracking-tight">{t('prompt.title')}</h2>
        <p className="text-sm text-muted-foreground">{t('prompt.hint')}</p>
        <CopyField variant="block" value={t('prompt.text', { url })} what={t('copy.whatPrompt')} />
      </section>

      <section className="rise flex flex-col gap-2 lg:col-start-1 lg:row-start-4 xl:col-start-3 xl:row-start-2" style={{ '--i': 4 } as React.CSSProperties}>
        <h2 className="text-base font-bold tracking-tight">{t('system.title')}</h2>
        <p className="text-sm text-muted-foreground">{t('system.hint')}</p>
        <CopyField variant="block" value={t('system.text')} what={t('copy.whatSystem')} />
      </section>
    </main>
  )
}
