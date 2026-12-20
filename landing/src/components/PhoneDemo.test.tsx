import { act, render, screen } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { PhoneDemo, SCRIPT } from '@/components/PhoneDemo'
import i18n from '@/i18n'
import { useRomanian } from '@/test/helpers'

useRomanian()

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

describe('phone demo', () => {
  it('has a description for assistive tech', () => {
    render(<PhoneDemo />)
    expect(screen.getByRole('img')).toHaveAttribute('aria-label', expect.stringContaining('Exemplu animat'))
  })

  it('shows the whole conversation at once with reduced motion', () => {
    vi.stubGlobal('matchMedia', () => ({ matches: true }))
    render(<PhoneDemo />)
    expect(screen.getByText(/E un client nou/)).toBeInTheDocument()
    expect(screen.getByText('Ieri ai scos 4 devize:')).toBeInTheDocument()
    expect(screen.getByText(/perampa · logo upload-link/)).toBeInTheDocument()
    expect(screen.getByText(/\/upload\/k7q2m9x4tz/)).toBeInTheDocument()
    expect(screen.getByText(/Am ales logo-ul din galerie/)).toBeInTheDocument()
    expect(screen.getByText('Galerie · logo.png')).toBeInTheDocument()
    expect(screen.getByText(/perampa · members add/)).toBeInTheDocument()
    expect(screen.getAllByText(/coleg@service\.ro/).length).toBeGreaterThan(0)
    expect(screen.getByText('Iată datele lui Popescu Ionel:')).toBeInTheDocument()
    expect(screen.getByText('0721 555 019')).toBeInTheDocument()
    expect(screen.getAllByText(/^DEV 00[1-4]$/)).toHaveLength(4)
    expect(screen.getByText(/perampa · customers create/)).toBeInTheDocument()
    expect(screen.getByText(/perampa · cars create/)).toBeInTheDocument()
    expect(screen.getByText(/perampa · quotes create/)).toBeInTheDocument()
    expect(screen.getByText('442,86 lei')).toBeInTheDocument()
    expect(screen.getByText(/DEV 005_Marian Ionescu/)).toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'Vezi pașii' })).toHaveAttribute('href', '#install')
    expect(screen.getByRole('button', { name: /Copiază URL-ul conectorului/ })).toBeInTheDocument()
  })

  it('plays the messages one after another', async () => {
    vi.useFakeTimers()
    render(<PhoneDemo />)
    expect(screen.queryByText(/Deschide linkul de pe telefon/)).toBeNull()
    await act(() => vi.advanceTimersByTimeAsync(6000))
    expect(screen.getByText(/Deschide linkul de pe telefon/)).toBeInTheDocument()
    expect(screen.queryByText(/E un client nou/)).toBeNull()
    expect(screen.queryByText(/442,86/)).toBeNull()
  })

  it('ends with the call to action and can replay', async () => {
    vi.useFakeTimers()
    render(<PhoneDemo />)
    expect(screen.queryByRole('link', { name: 'Vezi pașii' })).toBeNull()
    await act(() => vi.advanceTimersByTimeAsync(150000))
    expect(screen.getByText('442,86 lei')).toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'Vezi pașii' })).toBeInTheDocument()
    await act(() => screen.getByRole('button', { name: 'Din nou' }).click())
    expect(screen.queryByRole('link', { name: 'Vezi pașii' })).toBeNull()
  })

  it('has a translation for every line of the script, in both languages', () => {
    for (const lng of ['ro', 'en']) {
      for (const s of SCRIPT) expect(i18n.exists(`demo.${s.key}`, { lng })).toBe(true)
    }
  })
})
