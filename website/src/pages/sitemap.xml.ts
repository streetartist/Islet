import type { APIRoute } from 'astro'
import { chapters } from '../lib/book'
import { items, pathOf } from '../lib/api'
import { asset, languages, locales, url } from '../lib/site'

export const GET: APIRoute = ({ site }) => {
  const full = (path: string) => new URL(path, site).href
  const routes = [
    '',
    'guide',
    'tutorial',
    'examples',
    'api',
    ...chapters('en').map((c) => c.path),
    ...items.map(pathOf),
  ]
  const entries = routes.flatMap((route) => {
    const variants = locales.map((lang) => ({ lang: languages[lang].tag, href: full(url(lang, route)) }))
    const all = [...variants, { lang: 'x-default', href: full(route ? url('en', route) : asset('')) }]
    const links = all
      .map((v) => '<xhtml:link rel="alternate" hreflang="' + v.lang + '" href="' + v.href + '"/>')
      .join('')
    return variants.map((v) => '<url><loc>' + v.href + '</loc>' + links + '</url>')
  })
  return new Response(
    '<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">\n' +
      entries.join('\n') +
      '\n</urlset>',
    { headers: { 'Content-Type': 'application/xml' } },
  )
}
