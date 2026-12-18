import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { LanguageSwitcher } from '@/components/LanguageSwitcher'
import i18n from '@/i18n'
import { useRomanian } from '@/test/helpers'

useRomanian()

describe('LanguageSwitcher', () => {
  it('moves the selection together with the language', async () => {
    const user = userEvent.setup()
    render(<LanguageSwitcher />)
    const ro = () => screen.getAllByRole('radio').find((r) => r.textContent === 'RO')!
    const en = () => screen.getAllByRole('radio').find((r) => r.textContent === 'EN')!
    expect(ro()).toBeChecked()
    expect(en()).not.toBeChecked()

    await user.click(en())
    expect(i18n.resolvedLanguage).toBe('en')
    expect(en()).toBeChecked()
    expect(ro()).not.toBeChecked()

    await user.click(ro())
    expect(ro()).toBeChecked()
    expect(en()).not.toBeChecked()
  })

  it('follows language changes made elsewhere', async () => {
    render(<LanguageSwitcher />)
    await i18n.changeLanguage('en')
    expect(await screen.findByRole('radio', { name: 'English', checked: true })).toBeInTheDocument()
  })
})
