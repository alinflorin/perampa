import { FileText } from 'lucide-react'
import { useTranslation } from 'react-i18next'
import { CopyButton } from '@/components/CopyButton'
import { getBaseUrl } from '@/lib/base-url'

export function Footer() {
  const { t } = useTranslation()
  const llmsUrl = `${getBaseUrl()}/llms.txt`
  return (
    <footer className="mx-auto flex w-full max-w-6xl flex-wrap items-center justify-between gap-x-6 gap-y-2 px-5 py-4 text-sm text-muted-foreground sm:px-8">
      <div className="flex items-center gap-1.5">
        <FileText className="size-4" aria-hidden />
        <a href="/llms.txt" className="font-mono text-xs underline-offset-4 hover:text-foreground hover:underline">
          {t('llms.link')}
        </a>
        <span className="hidden text-xs sm:inline">· {t('llms.hint')}</span>
        <CopyButton text={llmsUrl} what={t('copy.whatLlms')} />
      </div>
      <nav aria-label="Legal" className="flex items-center gap-5">
        <a href="/terms" className="underline-offset-4 hover:text-foreground hover:underline">{t('footer.terms')}</a>
        <a href="/privacy" className="underline-offset-4 hover:text-foreground hover:underline">{t('footer.privacy')}</a>
      </nav>
    </footer>
  )
}
