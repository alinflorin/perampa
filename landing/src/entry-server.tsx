import { renderToString } from 'react-dom/server'
import { I18nextProvider } from 'react-i18next'
import App, { resolvePage } from './App'
import i18n from './i18n'

export type Rendered = { html: string; title: string; description: string; lang: string }

/** Renders one page to static HTML in the given language (used only by scripts/prerender.mjs). */
export async function render(path: string, lang: 'ro' | 'en' = 'ro'): Promise<Rendered> {
  await i18n.changeLanguage(lang)
  const page = resolvePage(path)
  const html = renderToString(
    <I18nextProvider i18n={i18n}>
      <App path={path} />
    </I18nextProvider>,
  )
  return {
    html,
    lang,
    title: page === 'home' ? i18n.t('meta.title') : `${i18n.t(`${page}.title`)} – perampa`,
    description: i18n.t('meta.description'),
  }
}
