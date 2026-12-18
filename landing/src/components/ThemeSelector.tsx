import { Monitor, Moon, Sun } from 'lucide-react'
import { useTranslation } from 'react-i18next'
import { Segmented } from '@/components/Segmented'
import { THEMES, useTheme, type Theme } from '@/lib/theme'

const ICONS = { auto: Monitor, dark: Moon, light: Sun } as const

export function ThemeSelector() {
  const { t } = useTranslation()
  const { theme, setTheme } = useTheme()
  return (
    <Segmented<Theme>
      label={t('nav.theme.label')}
      value={theme}
      onChange={setTheme}
      options={THEMES.map((value) => {
        const Icon = ICONS[value]
        return { value, label: t(`nav.theme.${value}`), content: <Icon className="size-3.5" aria-hidden /> }
      })}
    />
  )
}
