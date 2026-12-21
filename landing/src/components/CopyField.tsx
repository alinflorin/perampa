import { cn } from '@/lib/utils'
import { CopyButton } from '@/components/CopyButton'

type Props = {
  value: string
  what: string
  /** Single line with monospace (URLs) or wrapped body text (prompts). */
  variant?: 'line' | 'block'
  className?: string
}

export function CopyField({ value, what, variant = 'line', className }: Props) {
  return (
    <div
      className={cn(
        'group flex gap-2 border-b-2 border-foreground/25 bg-transparent py-2 transition-colors focus-within:border-primary hover:border-primary',
        variant === 'line' ? 'items-center' : 'items-start',
        className,
      )}
    >
      {variant === 'line' ? (
        <code className="min-w-0 flex-1 select-all overflow-x-auto whitespace-nowrap py-1 font-mono text-sm [scrollbar-width:none]">
          {value}
        </code>
      ) : (
        <p className="min-w-0 flex-1 select-all py-1 text-sm leading-relaxed">{value}</p>
      )}
      <CopyButton text={value} what={what} />
    </div>
  )
}
