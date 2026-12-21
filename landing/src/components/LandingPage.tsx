import type { ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { ChevronDown } from 'lucide-react'
import { CopyField } from '@/components/CopyField'
import { PhoneDemo } from '@/components/PhoneDemo'
import { Button } from '@/components/ui/button'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { getBaseUrl } from '@/lib/base-url'

const AGENTS = ['gemini', 'chatgpt', 'claude', 'muse'] as const

type Item = { title: string; text: string }

function Step({ n, title, hint, children }: { n: number; title: string; hint: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-5">
      <div className="flex items-start gap-4">
        <span className="font-mono text-5xl font-light leading-none text-primary">{n}</span>
        <div className="pt-1">
          <h3 className="text-xl font-extrabold leading-tight tracking-tight">{title}</h3>
          <p className="mt-1 text-sm text-muted-foreground">{hint}</p>
        </div>
      </div>
      {children}
    </div>
  )
}

export function LandingPage() {
  const { t } = useTranslation()
  const url = getBaseUrl()
  const features = t('features.items', { returnObjects: true }) as Item[]
  const trust = t('trust.items', { returnObjects: true }) as Item[]
  const [first, ...rest] = t('hero.title').split(' ')

  return (
    <main className="mx-auto flex w-full max-w-6xl flex-1 flex-col gap-20 px-5 py-6 sm:px-8 lg:gap-28 lg:py-10">
      <section className="rise grid items-center gap-12 lg:grid-cols-[minmax(0,1fr)_auto] lg:gap-16">
        <div className="flex flex-col gap-6">
          <p className="font-mono text-xs font-semibold uppercase tracking-[0.2em] text-muted-foreground">{t('hero.eyebrow')}</p>
          <h1 className="text-balance text-6xl font-extrabold leading-[0.95] tracking-tighter sm:text-7xl lg:text-8xl">
            <span className="text-primary">{first}</span>{' '}
            {rest.join(' ')}
          </h1>
          <p className="max-w-lg text-pretty text-xl leading-snug text-muted-foreground">{t('hero.subtitle')}</p>
          <div className="flex flex-col gap-3 pt-2 sm:flex-row sm:items-center sm:gap-5">
            <Button asChild size="lg">
              <a href="#install">{t('hero.cta')}</a>
            </Button>
            <p className="text-sm text-muted-foreground">{t('hero.accounts')}</p>
          </div>
        </div>
        <div className="mx-auto lg:sticky lg:top-6">
          <PhoneDemo />
        </div>
      </section>

      <section className="rise">
        <ol className="border-y border-rule">
          {features.map((f, i) => (
            <li key={f.title} className="grid gap-2 border-b border-border py-7 last:border-b-0 md:grid-cols-[5rem_minmax(0,1fr)_minmax(0,1fr)] md:items-baseline md:gap-8">
              <span className="font-mono text-sm font-semibold text-accent-text">0{i + 1}</span>
              <h2 className="text-balance text-3xl font-extrabold leading-tight tracking-tight sm:text-4xl">{f.title}</h2>
              <p className="text-lg leading-snug text-muted-foreground">{f.text}</p>
            </li>
          ))}
        </ol>
      </section>

      <section id="install" aria-label={t('install.title')} className="rise flex scroll-mt-6 flex-col gap-10">
        <h2 className="text-balance text-4xl font-extrabold tracking-tighter sm:text-5xl">{t('install.title')}</h2>
        <div className="grid items-start gap-10 lg:grid-cols-[minmax(0,5fr)_minmax(0,6fr)] lg:gap-14">
          <Step n={1} title={t('install.copyTitle')} hint={t('install.copyHint')}>
            <CopyField value={url} what={t('copy.whatUrl')} className="py-2.5 text-base" />
          </Step>
          <Step n={2} title={t('tabs.title')} hint={t('install.pasteHint')}>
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
                        <span className="mt-0.5 font-mono text-xs font-bold text-accent-text">{i + 1}.</span>
                        <span>{step}</span>
                      </li>
                    ))}
                  </ol>
                </TabsContent>
              ))}
            </Tabs>
          </Step>
        </div>

        <details className="group border-y border-border py-4" open>
          <summary className="flex cursor-pointer list-none items-center justify-between gap-3 [&::-webkit-details-marker]:hidden">
            <span>
              <span className="block text-base font-bold tracking-tight">{t('advanced.title')}</span>
              <span className="block text-sm text-muted-foreground">{t('advanced.hint')}</span>
            </span>
            <ChevronDown className="size-5 shrink-0 text-muted-foreground transition-transform group-open:rotate-180" aria-hidden />
          </summary>
          <div className="mt-5 grid gap-6 md:grid-cols-2">
            <div className="flex flex-col gap-2">
              <h3 className="text-base font-bold tracking-tight">{t('prompt.title')}</h3>
              <p className="text-sm text-muted-foreground">{t('prompt.hint')}</p>
              <CopyField variant="block" value={t('prompt.text', { url })} what={t('copy.whatPrompt')} />
            </div>
            <div className="flex flex-col gap-2">
              <h3 className="text-base font-bold tracking-tight">{t('system.title')}</h3>
              <p className="text-sm text-muted-foreground">{t('system.hint')}</p>
              <CopyField variant="block" value={t('system.text')} what={t('copy.whatSystem')} />
            </div>
          </div>
        </details>
      </section>

      <section className="rise grid gap-8 md:grid-cols-3 md:gap-10">
        {trust.map((x) => (
          <div key={x.title} className="border-t border-rule pt-4">
            <h2 className="font-extrabold tracking-tight">{x.title}</h2>
            <p className="mt-1 text-sm leading-relaxed text-muted-foreground">{x.text}</p>
          </div>
        ))}
      </section>

      <section aria-label={t('final.title')} className="rise flex flex-col items-start gap-5 border-t border-rule pt-16 sm:pt-24">
        <h2 className="text-balance text-5xl font-extrabold tracking-tighter sm:text-7xl">{t('final.title')}</h2>
        <p className="max-w-lg text-xl text-muted-foreground">{t('final.text')}</p>
        <CopyField value={url} what={t('copy.whatUrl')} className="w-full max-w-lg py-2.5 text-base" />
      </section>
    </main>
  )
}
