import { ArrowUp, Check, FileText, Wrench, Link2, Phone, RotateCcw, Sparkles, Upload, UserPlus } from 'lucide-react'
import { CopyField } from '@/components/CopyField'
import { Button } from '@/components/ui/button'
import { useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { getBaseUrl } from '@/lib/base-url'

type Card = 'quote' | 'pdf' | 'link' | 'list' | 'gallery' | 'upload' | 'member' | 'contact'
export type Step =
  | { who: 'user'; key: 'u1' | 'u2' | 'u3' | 'u4' | 'u5' | 'u6' | 'u7' | 'u8' | 'g1'; card?: Card }
  | { who: 'agent'; key: 'a1' | 'a2' | 'a3' | 'a4' | 'a5' | 'a6' | 'a7' | 'a8'; tools?: string[]; card?: Card }

/** The conversation, in order. Texts live in the translations under "demo". */
export const SCRIPT: Step[] = [
  { who: 'user', key: 'u6' },
  { who: 'agent', key: 'a6', tools: ['logo upload-link'], card: 'upload' },
  { who: 'user', key: 'g1', card: 'gallery' },
  { who: 'user', key: 'u7' },
  { who: 'agent', key: 'a7', tools: ['members add'], card: 'member' },
  { who: 'user', key: 'u1' },
  { who: 'agent', key: 'a1' },
  { who: 'user', key: 'u2' },
  { who: 'agent', key: 'a2', tools: ['customers create', 'cars create', 'quotes create'], card: 'quote' },
  { who: 'user', key: 'u3' },
  { who: 'agent', key: 'a3', tools: ['quotes pdf'], card: 'pdf' },
  { who: 'user', key: 'u4' },
  { who: 'agent', key: 'a4', tools: ['quotes share'], card: 'link' },
  { who: 'user', key: 'u5' },
  { who: 'agent', key: 'a5', tools: ['quotes list'], card: 'list' },
  { who: 'user', key: 'u8' },
  { who: 'agent', key: 'a8', tools: ['customers list'], card: 'contact' },
]

const TYPE_MS = 18
const THINK_MS = 950
const GAP_MS = 650
const CTA_DELAY_MS = 1800

type QuoteLine = { name: string; detail: string; price: string }
type ListRow = { no: string; customer: string; car: string }

function CardView({ card }: { card: Card }) {
  const { t } = useTranslation()
  const box = 'mt-1.5 rounded-xl border bg-background/70 p-2 text-[11px] leading-snug'
  if (card === 'quote') {
    const lines = t('demo.quote.lines', { returnObjects: true }) as QuoteLine[]
    return (
      <div className={box}>
        <p className="font-bold">{t('demo.quote.title')}</p>
        <p className="mb-1.5 font-mono text-[10px] text-muted-foreground">{t('demo.quote.meta')}</p>
        <ul className="flex flex-col gap-1">
          {lines.map((l) => (
            <li key={l.name} className="flex justify-between gap-2">
              <span>{l.name}<span className="block font-mono text-[10px] text-muted-foreground">{l.detail}</span></span>
              <span className="font-mono">{l.price}</span>
            </li>
          ))}
        </ul>
        <dl className="mt-1.5 grid grid-cols-[1fr_auto] gap-x-2 border-t pt-1.5 font-mono text-[10px] text-muted-foreground">
          <dt>{t('demo.quote.net')}</dt><dd className="text-right">{t('demo.quote.netValue')}</dd>
          <dt>{t('demo.quote.vat')}</dt><dd className="text-right">{t('demo.quote.vatValue')}</dd>
          <dt className="mt-0.5 text-[11px] font-bold text-foreground">{t('demo.quote.gross')}</dt>
          <dd className="mt-0.5 text-right text-[11px] font-bold text-foreground">{t('demo.quote.grossValue')}</dd>
        </dl>
      </div>
    )
  }
  if (card === 'list') {
    const rows = t('demo.list.rows', { returnObjects: true }) as ListRow[]
    return (
      <div className={box}>
        <ul className="flex flex-col gap-1.5">
          {rows.map((r) => (
            <li key={r.no} className="flex justify-between gap-2">
              <span className="font-semibold">{r.customer}<span className="block font-mono text-[10px] font-normal text-muted-foreground">{r.car}</span></span>
              <span className="font-mono">{r.no}</span>
            </li>
          ))}
        </ul>
      </div>
    )
  }
  if (card === 'gallery') {
    const tones = ['bg-muted', 'bg-accent/30', 'bg-muted', 'bg-accent/20', 'bg-primary/15', 'bg-muted']
    return (
      <div className={box + ' text-foreground'}>
        <div className="grid grid-cols-3 gap-1" aria-hidden>
          {tones.map((tone, i) => (
            <span key={i} className={'relative flex aspect-square items-center justify-center rounded-md ' + tone + (i === 4 ? ' ring-2 ring-primary' : '')}>
              {i === 4 && <Wrench className="size-4 text-accent-text" />}
              {i === 4 && <Check className="absolute right-0.5 top-0.5 size-3 rounded-full bg-primary p-0.5 text-primary-foreground" />}
            </span>
          ))}
        </div>
        <p className="mt-1.5 flex items-center justify-between gap-2 font-mono text-[10px] text-muted-foreground">
          <span>{t('demo.gallery.file')}</span>
          <span className="inline-flex items-center gap-1 text-foreground"><Check className="size-3 text-accent-text" />{t('demo.gallery.done')}</span>
        </p>
      </div>
    )
  }
  if (card === 'upload') {
    const host = getBaseUrl().replace(/^https?:\/\//, '')
    return (
      <div className={box}>
        <p className="mb-1 flex items-center gap-1.5 font-bold"><Upload className="size-3.5 text-accent-text" aria-hidden />{t('demo.upload.title')}</p>
        <p className="break-all font-mono text-[10px]">{host}/upload/k7q2m9x4tz</p>
        <p className="text-muted-foreground">{t('demo.upload.meta')}</p>
      </div>
    )
  }
  if (card === 'member')
    return (
      <div className={box + ' flex items-center gap-2'}>
        <UserPlus className="size-6 shrink-0 text-accent-text" aria-hidden />
        <span className="min-w-0"><span className="block break-all font-semibold">coleg@service.ro</span><span className="text-muted-foreground">{t('demo.member.role')}</span></span>
      </div>
    )
  if (card === 'contact')
    return (
      <div className={box + ' flex items-center gap-2'}>
        <Phone className="size-6 shrink-0 text-accent-text" aria-hidden />
        <span className="min-w-0"><span className="block font-semibold">{t('demo.contact.name')}</span><span className="font-mono">{t('demo.contact.phone')}</span></span>
      </div>
    )
  if (card === 'pdf')
    return (
      <div className={box + ' flex items-center gap-2'}>
        <FileText className="size-7 shrink-0 text-accent-text" aria-hidden />
        <span className="min-w-0"><span className="block break-words font-semibold">{t('demo.pdf.name')}</span><span className="text-muted-foreground">{t('demo.pdf.meta')}</span></span>
      </div>
    )
  const host = getBaseUrl().replace(/^https?:\/\//, '')
  return (
    <div className={box}>
      <p className="mb-1 flex items-center gap-1.5 font-bold"><Link2 className="size-3.5 text-accent-text" aria-hidden />{t('demo.link.title')}</p>
      <p className="break-all font-mono text-[10px]">{host}/s/9fK2xQ…</p>
      <p className="text-muted-foreground">{t('demo.link.meta')}</p>
    </div>
  )
}

function Bubble({ step }: { step: Step }) {
  const { t } = useTranslation()
  if (step.who === 'user')
    return (
      <div className="msg-in ml-auto max-w-[85%] rounded-2xl rounded-br-sm bg-primary px-3 py-1.5 text-xs leading-snug text-primary-foreground">
        {t(`demo.${step.key}`)}
        {step.card && <CardView card={step.card} />}
      </div>
    )
  return (
    <div className="msg-in max-w-[92%] self-start rounded-2xl rounded-bl-sm bg-muted px-3 py-1.5 text-xs leading-snug">
      {step.tools && (
        <div className="mb-1 flex flex-col items-start gap-1">
          {step.tools.map((tool) => (
            <p key={tool} className="inline-flex items-center gap-1 rounded-full border bg-background/70 px-2 py-0.5 font-mono text-[10px] text-muted-foreground">
              <Check className="size-3 text-accent-text" aria-hidden />perampa · {tool}
            </p>
          ))}
        </div>
      )}
      <p>{t(`demo.${step.key}`)}</p>
      {step.card && <CardView card={step.card} />}
    </div>
  )
}

/** Fake phone with a self-playing chat. Purely decorative: the real description is the aria-label. */
export function PhoneDemo() {
  const { t, i18n } = useTranslation()
  const [shown, setShown] = useState(0)
  const [composer, setComposer] = useState('')
  const [thinking, setThinking] = useState(false)
  const [cta, setCta] = useState(false)
  const [run, setRun] = useState(0)
  const scroller = useRef<HTMLDivElement>(null)

  useEffect(() => {
    if (window.matchMedia?.('(prefers-reduced-motion: reduce)').matches) {
      setShown(SCRIPT.length)
      setCta(true)
      return
    }
    let cancelled = false
    const timers = new Set<ReturnType<typeof setTimeout>>()
    const wait = (ms: number) =>
      new Promise<void>((resolve) => {
        const id = setTimeout(() => {
          timers.delete(id)
          resolve()
        }, ms)
        timers.add(id)
      })
    async function play() {
      {
        setCta(false)
        setComposer('')
        setShown(0)
        await wait(GAP_MS)
        for (let i = 0; i < SCRIPT.length && !cancelled; i++) {
          const step = SCRIPT[i]
          if (step.who === 'user') {
            const text = i18n.t(`demo.${step.key}`)
            for (let c = 1; c <= text.length && !cancelled; c++) {
              setComposer(text.slice(0, c))
              await wait(TYPE_MS)
            }
            await wait(350)
            setComposer('')
          } else {
            setThinking(true)
            await wait(THINK_MS)
            setThinking(false)
          }
          if (cancelled) return
          setShown(i + 1)
          await wait(GAP_MS)
        }
        await wait(CTA_DELAY_MS)
        if (!cancelled) setCta(true)
      }
    }
    void play()
    return () => {
      cancelled = true
      timers.forEach(clearTimeout)
    }
  }, [i18n, run])

  useEffect(() => {
    scroller.current?.scrollTo?.({ top: scroller.current.scrollHeight, behavior: 'smooth' })
  }, [shown, thinking, cta])

  return (
    <div className="relative mx-auto aspect-[9/18.5] w-full max-w-md shrink-0 xl:h-[min(35rem,calc(100dvh-10rem))] xl:min-h-[28rem] xl:w-auto xl:max-w-none rounded-[2.4rem] border-[6px] border-foreground/85 bg-background shadow-[0_30px_80px_-30px_var(--glow)] dark:border-foreground/30">
      <div className="pointer-events-none absolute left-1/2 top-2 z-10 h-4 w-16 -translate-x-1/2 rounded-full bg-foreground/85 dark:bg-foreground/30" aria-hidden />
      <div className="relative h-full overflow-hidden rounded-[1.9rem]">
        <div role="img" aria-label={t('demo.label')} className="flex h-full flex-col">
          <header className="flex items-center gap-2 border-b bg-card px-3 pb-2 pt-7">
            <span className="flex size-7 items-center justify-center rounded-full bg-primary text-primary-foreground"><Sparkles className="size-3.5" /></span>
            <span className="text-sm font-bold">{t('demo.agent')}</span>
          </header>
          <div
            ref={scroller}
            className={'flex flex-1 flex-col gap-2 overflow-y-auto overscroll-contain px-2.5 py-3 [scrollbar-width:none] ' + (cta ? 'pb-52' : '')}
          >
            {SCRIPT.slice(0, shown).map((s) => <Bubble key={s.key} step={s} />)}
            {thinking && (
              <div className="msg-in flex w-fit gap-1 self-start rounded-2xl rounded-bl-sm bg-muted px-3 py-2.5" data-testid="typing">
                <span className="dot size-1.5 rounded-full bg-muted-foreground" />
                <span className="dot size-1.5 rounded-full bg-muted-foreground" style={{ animationDelay: '0.15s' }} />
                <span className="dot size-1.5 rounded-full bg-muted-foreground" style={{ animationDelay: '0.3s' }} />
              </div>
            )}
          </div>
          <footer className="flex items-end gap-1.5 border-t bg-card px-2.5 py-2">
            <p className="min-h-7 flex-1 rounded-2xl border bg-background px-3 py-1.5 text-xs leading-snug">
              {composer ? <span>{composer}<span className="caret" /></span> : <span className="text-muted-foreground">{t('demo.placeholder')}</span>}
            </p>
            <span className={'flex size-7 shrink-0 items-center justify-center rounded-full transition-colors ' + (composer ? 'bg-primary text-primary-foreground' : 'bg-muted text-muted-foreground')}><ArrowUp className="size-4" /></span>
          </footer>
        </div>
        {cta && (
          <section aria-label={t('demo.cta.title')} className="sheet-in absolute inset-x-0 bottom-0 z-20 flex flex-col gap-2 rounded-t-3xl border-t bg-card px-3.5 pb-3.5 pt-3 shadow-[0_-12px_30px_-12px_var(--glow)] backdrop-blur-md">
            <h3 className="text-sm font-extrabold leading-tight tracking-tight">{t('demo.cta.title')}</h3>
            <p className="text-[11px] leading-snug text-muted-foreground">{t('demo.cta.text')}</p>
            <CopyField value={getBaseUrl()} what={t('copy.whatUrl')} className="px-2 py-1 [&_code]:text-xs" />
            <div className="flex gap-2">
              <Button asChild size="sm" className="flex-1">
                <a href="#install">{t('demo.cta.steps')}</a>
              </Button>
              <Button size="sm" variant="ghost" onClick={() => setRun((n) => n + 1)}>
                <RotateCcw className="size-3.5" aria-hidden />
                {t('demo.cta.replay')}
              </Button>
            </div>
          </section>
        )}
      </div>
    </div>
  )
}
