import type { APIRoute } from 'astro'
import { exampleList } from '../lib/examples'
import { chapters, shortText } from '../lib/book'
import { locales, t, url, type Lang } from '../lib/site'
import { items, nameOf, apiUrl, about, summary, qualified } from '../lib/api'

export const getStaticPaths = () => locales.map((lang) => ({ params: { lang } }))

export const GET: APIRoute = ({ params }) => {
  const lang = params.lang as Lang
  const tr = t(lang)
  const records: { group: string; title: string; text: string; url: string; keywords?: string }[] = []
  records.push({
    group: 'Islet',
    title: tr('文档目录', 'Documentation'),
    text: tr('按主题查找学习资料。', 'Browse the guides by topic.'),
    url: url(lang, 'guide'),
  })
  records.push({
    group: 'Islet',
    title: tr('调色台教程', 'Palette editor tutorial'),
    text: tr('四节课写出一个原生应用。', 'Build a native app in four lessons.'),
    url: url(lang, 'tutorial'),
  })
  for (const article of chapters(lang)) {
    const { page, path, title, description, category, keywords } = article
    const address = url(lang, path)
    records.push({ group: category, title, text: description, url: address, keywords })
    const sections = page
      .rawContent()
      .split(/^## [^\n]*\n/gm)
      .slice(1)
    const headings = page.getHeadings().filter((h) => h.depth === 2)
    if (sections.length !== headings.length) throw Error('Check headings in ' + path)
    headings.forEach(({ text, slug }, i) =>
      records.push({
        group: title,
        title: text,
        text: shortText(sections[i]),
        url: address + '#' + encodeURIComponent(slug),
      }),
    )
  }
  records.push({
    group: 'Islet',
    title: tr('原生应用示例', 'Native examples'),
    text: tr('示例截图、源代码和本地运行命令。', 'Screenshots, source code and local run commands.'),
    url: url(lang, 'examples'),
  })
  records.push({
    group: 'Islet',
    title: tr('浏览器交互示例', 'Interactive demos'),
    text: tr(
      '实时材质、图文绕排与十万行虚拟列表。',
      'Try shaders, text flow and a virtual list with 100,000 rows.',
    ),
    url: url(lang) + '#lab',
  })
  records.push({
    group: 'Islet',
    title: tr('API 参考', 'API reference'),
    text: tr('查看所有类型、函数、宏和方法。', 'Look up types, functions, macros and methods.'),
    url: url(lang, 'api'),
  })
  for (const demo of exampleList(lang)) {
    records.push({
      group: tr('示例', 'Examples'),
      title: demo.title + ' · ' + demo.label,
      url: url(lang, 'examples') + '#' + demo.id,
      text: demo.description,
      keywords: demo.id,
    })
  }
  for (const item of items) {
    const group = 'API · ' + (item.module ? item.module + ' · ' : '') + item.kind
    const name = nameOf(item)
    records.push({
      group,
      title: name,
      url: apiUrl(lang, item),
      text: summary(item, lang),
      keywords: qualified(item),
    })
    for (const method of item.members) {
      const title = name + '::' + method.name
      records.push({
        group: 'API',
        title,
        url: apiUrl(lang, item, method.name),
        text: [about(item, method, lang).replaceAll('`', ''), method.code.replace(/\s+/g, ' ')]
          .filter(Boolean)
          .join(' '),
      })
    }
  }
  return new Response(JSON.stringify(records), {
    headers: { 'Content-Type': 'application/json; charset=utf-8' },
  })
}
