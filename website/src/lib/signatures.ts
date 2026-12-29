import { createHighlighter } from 'shiki'
import { items, apiUrl, type Item } from './api'
import type { Lang } from './site'

// Syntax highlighting and type links are built on the server. No parser ships to readers.
const highlighter = createHighlighter({ langs: ['rust'], themes: ['github-light', 'github-dark'] })
const byName = new Map(items.filter((p) => /^[A-Z]/.test(p.name)).map((p) => [p.name, p]))
const cache = new Map<string, string>()
export async function signature(code: string, page: Item, lang: Lang) {
  const key = lang + '|' + page.key + '|' + code
  const saved = cache.get(key)
  if (saved) return saved
  const high = await highlighter
  const html = high.codeToHtml(code, {
    lang: 'rust',
    themes: { light: 'github-light', dark: 'github-dark' },
    transformers: [
      {
        pre(node) {
          this.addClassToHast(node, 'astro-code')
        },
        span(node) {
          const text = node.children[0]
          if (text?.type !== 'text') return
          const target = byName.get(text.value)
          if (!target || target.key === page.key) return
          node.tagName = 'a'
          node.properties.href = apiUrl(lang, target)
        },
      },
    ],
  })
  cache.set(key, html)
  return html
}
