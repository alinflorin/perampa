import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { ThemeSelector } from '@/components/ThemeSelector'
import { THEME_KEY } from '@/lib/theme'
import { useRomanian } from '@/test/helpers'

useRomanian()

afterEach(() => vi.unstubAllGlobals())

describe('ThemeSelector', () => {
  it('defaults to auto', () => {
    render(<ThemeSelector />)
    expect(screen.getByRole('radio', { name: 'Automat' })).toBeChecked()
    expect(document.documentElement).not.toHaveClass('dark')
  })

  it('switches to dark and light and persists the choice', async () => {
    const user = userEvent.setup()
    render(<ThemeSelector />)
    await user.click(screen.getByRole('radio', { name: 'Întunecat' }))
    expect(document.documentElement).toHaveClass('dark')
    expect(localStorage.getItem(THEME_KEY)).toBe('dark')
    await user.click(screen.getByRole('radio', { name: 'Luminos' }))
    expect(document.documentElement).not.toHaveClass('dark')
    expect(localStorage.getItem(THEME_KEY)).toBe('light')
  })

  it('restores the stored theme', () => {
    localStorage.setItem(THEME_KEY, 'dark')
    render(<ThemeSelector />)
    expect(screen.getByRole('radio', { name: 'Întunecat' })).toBeChecked()
    expect(document.documentElement).toHaveClass('dark')
  })

  it('follows the system preference in auto mode', () => {
    vi.stubGlobal('matchMedia', (q: string) => ({
      matches: q.includes('dark'),
      addEventListener: () => {},
      removeEventListener: () => {},
    }))
    render(<ThemeSelector />)
    expect(document.documentElement).toHaveClass('dark')
  })
})
