import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import App from '@/App'
import { useRomanian } from '@/test/helpers'

useRomanian()

describe('landing page', () => {
  it('shows the MCP URL with a copy button', async () => {
    const user = userEvent.setup()
    render(<App path="/" />)
    const origin = window.location.origin
    expect(screen.getAllByText(origin).length).toBeGreaterThan(0)
    await user.click(screen.getByRole('button', { name: /Copiază URL-ul conectorului/ }))
    expect(await navigator.clipboard.readText()).toBe(origin)
  })

  it('has copy buttons for the install prompt, system prompt and llms.txt', async () => {
    const user = userEvent.setup()
    render(<App path="/" />)
    await user.click(screen.getByRole('button', { name: /promptul de instalare/ }))
    expect(await navigator.clipboard.readText()).toContain(window.location.origin)
    await user.click(screen.getByRole('button', { name: /linia de system prompt/ }))
    expect(await navigator.clipboard.readText()).toContain('conectorul perampa')
    await user.click(screen.getByRole('button', { name: /llms\.txt/ }))
    expect(await navigator.clipboard.readText()).toBe(`${window.location.origin}/llms.txt`)
  })

  it('has one tab per assistant and switches the steps', async () => {
    const user = userEvent.setup()
    render(<App path="/" />)
    const tabs = screen.getAllByRole('tab').map((t) => t.textContent)
    expect(tabs).toEqual(['Gemini', 'ChatGPT', 'Claude', 'Muse'])
    expect(screen.getByRole('tab', { name: 'Claude' })).toHaveAttribute('aria-selected', 'true')
    await user.click(screen.getByRole('tab', { name: 'Muse' }))
    const panel = screen.getByRole('tabpanel')
    expect(within(panel).getAllByRole('listitem')).toHaveLength(3)
    expect(panel).toHaveTextContent('Muse')
  })

  it('links to llms.txt, terms and privacy', () => {
    render(<App path="/" />)
    expect(screen.getByRole('link', { name: 'llms.txt' })).toHaveAttribute('href', '/llms.txt')
    expect(screen.getByRole('link', { name: 'Termeni și condiții' })).toHaveAttribute('href', '/terms')
    expect(screen.getByRole('link', { name: 'Politica de confidențialitate' })).toHaveAttribute('href', '/privacy')
  })

  it('switches language between Romanian and English', async () => {
    const user = userEvent.setup()
    render(<App path="/" />)
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Hârtiile service-ului')
    await user.click(screen.getByRole('radio', { name: 'English' }))
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Run your garage paperwork')
    expect(document.documentElement.lang).toBe('en')
    expect(screen.getByRole('link', { name: 'Terms of Service' })).toBeInTheDocument()
    await user.click(screen.getByRole('radio', { name: 'Română' }))
    expect(document.documentElement.lang).toBe('ro')
  })
})
