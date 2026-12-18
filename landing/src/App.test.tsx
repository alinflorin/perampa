import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import App, { resolvePage } from '@/App'
import { useRomanian } from '@/test/helpers'

useRomanian()

describe('resolvePage', () => {
  it.each([
    ['/', 'home'],
    ['', 'home'],
    ['/terms', 'terms'],
    ['/terms/', 'terms'],
    ['/privacy', 'privacy'],
    ['/PRIVACY/', 'privacy'],
    ['/unknown', 'home'],
  ])('%s -> %s', (path, page) => {
    expect(resolvePage(path)).toBe(page)
  })
})

describe('legal pages', () => {
  it('renders the terms with the draft notice and the contact placeholder', () => {
    render(<App path="/terms" />)
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Termeni și condiții')
    expect(screen.getByRole('note')).toHaveTextContent('nu reprezintă consultanță juridică')
    expect(screen.getAllByText(/\[contact email to be set by the maintainer\]/).length).toBeGreaterThan(0)
    expect(screen.getAllByRole('heading', { level: 2 }).length).toBeGreaterThanOrEqual(8)
    expect(screen.getByRole('link', { name: /Înapoi la perampa/ })).toHaveAttribute('href', '/')
  })

  it('renders the privacy policy in English after switching language', async () => {
    const user = userEvent.setup()
    render(<App path="/privacy" />)
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Politica de confidențialitate')
    await user.click(screen.getByRole('radio', { name: 'English' }))
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Privacy Policy')
    expect(screen.getByText(/does not use analytics/)).toBeInTheDocument()
    expect(document.title).toBe('Privacy Policy – perampa')
  })
})
