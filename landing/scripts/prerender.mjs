// Prerenders the landing, /terms and /privacy in Romanian (the default language) into dist/.
// Run after "vite build" and "vite build --ssr src/entry-server.tsx --outDir dist-ssr".
import { mkdir, readFile, writeFile } from 'node:fs/promises'
import path from 'node:path'
import { pathToFileURL } from 'node:url'

const root = path.resolve(import.meta.dirname, '..')
const dist = path.join(root, 'dist')
const { render } = await import(pathToFileURL(path.join(root, 'dist-ssr', 'entry-server.js')).href)

const template = await readFile(path.join(dist, 'index.html'), 'utf8')
const BASE = '%%BASE_URL%%'
const esc = (s) => s.replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;')

const pages = [
  { route: '/', file: 'index.html' },
  { route: '/terms', file: 'terms/index.html' },
  { route: '/privacy', file: 'privacy/index.html' },
]

for (const { route, file } of pages) {
  const r = await render(route, 'ro')
  const url = route === '/' ? `${BASE}/` : `${BASE}${route}`
  let html = template
    .replace(/<html lang="[^"]*"/, `<html lang="${r.lang}"`)
    .replace(/<title>[\s\S]*?<\/title>/, () => `<title>${esc(r.title)}</title>`)
    .replace(/(<meta name="description" content=")[^"]*"/, (_, a) => `${a}${esc(r.description)}"`)
    .replace(/(<meta property="og:title" content=")[^"]*"/, (_, a) => `${a}${esc(r.title)}"`)
    .replace(/(<meta property="og:description" content=")[^"]*"/, (_, a) => `${a}${esc(r.description)}"`)
    .replace(/(<meta property="og:url" content=")[^"]*"/, (_, a) => `${a}${url}"`)
    .replace(/(<link rel="canonical" href=")[^"]*"/, (_, a) => `${a}${url}"`)
    .replace('<div id="root"></div>', () => `<div id="root">${r.html}</div>`)
  if (!html.includes(r.html)) throw new Error(`prerender failed for ${route}`)
  const out = path.join(dist, file)
  await mkdir(path.dirname(out), { recursive: true })
  await writeFile(out, html)
  console.log(`prerendered ${route} -> dist/${file}`)
}
