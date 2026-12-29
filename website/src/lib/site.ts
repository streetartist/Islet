export const languages = {
  zh: { name: '简体中文', tag: 'zh-Hans', short: '中文' },
  en: { name: 'English', tag: 'en', short: 'EN' },
} as const
export type Lang = keyof typeof languages
export const locales = Object.keys(languages) as Lang[]
export const isZh = (locale: Lang) => locale === 'zh'
export const t = (locale: Lang) => (zh: string, en: string) => (isZh(locale) ? zh : en)
export const version = '1.0.0'
export const repo = 'https://github.com/streetartist/Islet'
export const github = (path: string, dir = false) => `${repo}/${dir ? 'tree' : 'blob'}/main/${path}`
export const root = import.meta.env.BASE_URL.replace(/\/*$/, '/')
export const asset = (path: string) => root + path.replace(/^\/+/, '')
export const url = (lang: Lang, path = '') =>
  asset(`${lang}/${path ? path.replace(/^\/+|\/+$/g, '') + '/' : ''}`)
export const link =
  (lang: Lang) =>
  (path = '') =>
    url(lang, path)
export const nav = (lang: Lang) => {
  const tr = t(lang)
  return [
    { name: tr('文档', 'Docs'), path: 'guide', group: 'guide' },
    { name: tr('教程', 'Tutorial'), path: 'tutorial', group: 'tutorial' },
    { name: tr('示例', 'Examples'), path: 'examples', group: 'examples' },
    { name: 'API', path: 'api', group: 'api' },
  ]
}
