import type { MarkdownInstance } from 'astro'
import type { Lang } from './site'
import { t } from './site'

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
