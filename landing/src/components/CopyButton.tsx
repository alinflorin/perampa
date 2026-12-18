import { Check, Copy } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Button } from '@/components/ui/button'
import { copyText } from '@/lib/clipboard'
import { cn } from '@/lib/utils'

type Props = {
  text: string
  /** Already translated description of what is copied, e.g. "the connector URL". */
  what: string
  showLabel?: boolean
  className?: string
}

type State = 'idle' | 'copied' | 'failed'

export function CopyButton({ text, what, showLabel = false, className }: Props) {
  const { t } = useTranslation()
  const [state, setState] = useState<State>('idle')
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)

  useEffect(() => () => clearTimeout(timer.current), [])

  async function onClick() {
    const ok = await copyText(text)
    setState(ok ? 'copied' : 'failed')
    clearTimeout(timer.current)
    timer.current = setTimeout(() => setState('idle'), 2000)
  }

  const copied = state === 'copied'
  const label = copied ? t('copy.copied') : state === 'failed' ? t('copy.failed') : t('copy.copy')

  return (
    <>
      <Button
        type="button"
        variant={copied ? 'default' : 'secondary'}
        size={showLabel ? 'sm' : 'icon'}
        className={cn(!showLabel && 'size-8', className)}
        aria-label={t('copy.label', { what })}
        title={t('copy.label', { what })}
        data-copied={copied || undefined}
        onClick={onClick}
      >
        {copied ? <Check key="ok" className="pop size-4" aria-hidden /> : <Copy className="size-4" aria-hidden />}
        {showLabel && <span aria-hidden>{label}</span>}
      </Button>
      <span role="status" aria-live="polite" className="sr-only">
        {copied ? t('copy.done', { what }) : state === 'failed' ? t('copy.failed') : ''}
      </span>
    </>
  )
}
