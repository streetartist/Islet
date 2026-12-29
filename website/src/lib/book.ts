import type { MarkdownInstance } from 'astro'
import type { Lang } from './site'
import { locales, t } from './site'

export interface Front {
  title: string
  description: string
  keywords: string
}
export type Page = MarkdownInstance<Front>
const files = import.meta.glob<Page>('../book/**/*.md', { eager: true })
const sections = [
  {
    zh: '开始使用',
    en: 'Getting started',
    icon: 'book',
    slugs: ['start', 'integrate', 'model', 'platforms'],
  },
  {
    zh: '教程 · 调色台',
    en: 'Tutorial · Palette editor',
    icon: 'control',
    slugs: ['palette', 'mix', 'preview', 'polish'],
    tutorial: true,
  },
  {
    zh: '构建界面',
    en: 'Building interfaces',
    icon: 'layout',
    slugs: ['state', 'layout', 'controls', 'themes', 'lists', 'windows'],
  },
  {
    zh: '文字与图形',
    en: 'Text and graphics',
    icon: 'path',
    slugs: ['typography', 'flow', 'drawing', 'motion', 'shaders'],
  },
  {
    zh: '工程实践',
    en: 'In practice',
    icon: 'code',
    slugs: ['jobs', 'access', 'performance', 'testing', 'browser', 'troubleshooting', 'releases'],
  },
]
export function sidebar(lang: Lang) {
  return sections
    .map((section) => {
      const items = section.slugs.flatMap((slug) => {
        const path = (section.tutorial ? 'tutorial/' : 'guide/') + slug
        const page = files[`../book/${lang}/${path}.md`]
        return page
          ? [{ slug, path, page, ...page.frontmatter, category: section[lang], tutorial: !!section.tutorial }]
          : []
      })
      return { items, title: section[lang], icon: section.icon }
    })
    .filter((section) => section.items.length)
}
export const chapters = (lang: Lang) => sidebar(lang).flatMap((g) => g.items)
export const topic = (lang: Lang, slug: string) => chapters(lang).find((item) => item.slug === slug)
export function shortText(input: string) {
  return input
    .replace(/^---[\s\S]*?---\s*/, '')
    .replace(/```[^\n]*\n([\s\S]*?)```/g, ' $1 ')
    .replace(/<[^>]+>/g, ' ')
    .replace(/!?\[([^\]]+)\]\([^)]+\)/g, '$1')
    .replace(/[`*#|>]/g, ' ')
    .replace(/\s+/g, ' ')
    .trim()
}
export const docGroup = (lang: Lang) => t(lang)('文档', 'Guides')

// Translated subsection links use ordinal position to bridge localized headings.
const linked = new Set<string>()
for (const group of sections) {
  for (const slug of group.slugs) {
    const path = (group.tutorial ? 'tutorial/' : 'guide/') + slug
    let sectionsInFirstLanguage: number | undefined
    let examples: string | undefined
    for (const lang of locales) {
      const key = '../book/' + lang + '/' + path + '.md'
      if (linked.has(key)) throw Error('Duplicate chapter in navigation ' + key)
      linked.add(key)
      const page = files[key]
      if (!page) throw Error('Missing chapter ' + key)
      const { title, description, keywords } = page.frontmatter
      if (!title?.trim() || !description?.trim() || !keywords?.trim())
        throw Error('Missing chapter metadata ' + key)
      const count = page.getHeadings().filter((h) => h.depth === 2).length
      const code = [...page.rawContent().matchAll(/`{3}rust\r?\n([\s\S]*?)`{3}/g)]
        .map((m) => m[1].replaceAll('\r\n', '\n').trim())
        .join('\n')
      examples ??= code
      if (examples !== code) throw Error('Different Rust code in translations of ' + path)
      sectionsInFirstLanguage ??= count
      if (count !== sectionsInFirstLanguage) throw Error('Unpaired headings in ' + path)
    }
  }
}
for (const file in files) if (!linked.has(file)) throw Error('Unlisted chapter ' + file)
