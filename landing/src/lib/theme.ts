import { useEffect, useState } from 'react'

export type Theme = 'auto' | 'dark' | 'light'
export const THEMES: Theme[] = ['auto', 'dark', 'light']
export const THEME_KEY = 'perampa-theme'

export function readStoredTheme(): Theme {
  try {
    const v = typeof window !== 'undefined' ? localStorage.getItem(THEME_KEY) : null
    if (v === 'dark' || v === 'light' || v === 'auto') return v
  } catch {
    // storage unavailable
  }
  return 'auto'
}

function systemPrefersDark(): boolean {
  return typeof window !== 'undefined' && !!window.matchMedia?.('(prefers-color-scheme: dark)').matches
}

export function applyTheme(theme: Theme) {
  const dark = theme === 'dark' || (theme === 'auto' && systemPrefersDark())
  const root = document.documentElement
  root.classList.toggle('dark', dark)
  root.style.colorScheme = dark ? 'dark' : 'light'
}

export function useTheme() {
  const [theme, setThemeState] = useState<Theme>(readStoredTheme)

  useEffect(() => {
    applyTheme(theme)
    if (theme !== 'auto' || !window.matchMedia) return
    const mql = window.matchMedia('(prefers-color-scheme: dark)')
    const onChange = () => applyTheme('auto')
    mql.addEventListener?.('change', onChange)
    return () => mql.removeEventListener?.('change', onChange)
  }, [theme])

  const setTheme = (next: Theme) => {
    try {
      localStorage.setItem(THEME_KEY, next)
    } catch {
      // storage unavailable
    }
    setThemeState(next)
  }

  return { theme, setTheme }
}
