import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { CopyButton } from '@/components/CopyButton'
import { useRomanian } from '@/test/helpers'

useRomanian()

describe('CopyButton', () => {
  it('has an accessible name that says what is copied', () => {
    render(<CopyButton text="abc" what="adresa perampa" />)
    expect(screen.getByRole('button', { name: 'Copiază adresa perampa' })).toBeInTheDocument()
  })

  it('copies the text and announces it', async () => {
    const user = userEvent.setup()
    render(<CopyButton text="https://example.test" what="the url" />)
    await user.click(screen.getByRole('button'))
    expect(await navigator.clipboard.readText()).toBe('https://example.test')
    expect(await screen.findByRole('status')).toHaveTextContent('the url: copiat')
    expect(screen.getByRole('button')).toHaveAttribute('data-copied', 'true')
  })
})
