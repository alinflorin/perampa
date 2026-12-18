import i18n from '@/i18n'
import { beforeEach } from 'vitest'

/** Resets the shared i18n instance to Romanian (the default) before every test. */
export function useRomanian() {
  beforeEach(async () => {
    await i18n.changeLanguage('ro')
  })
}
