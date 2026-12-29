import { readdir, readFile, stat } from 'node:fs/promises'
import { resolve, relative, sep, extname } from 'node:path'
import assert from 'node:assert/strict'
import { parse } from 'parse5'

const output = resolve('dist')
const files = new Set()
for (const name of await readdir(output, { recursive: true })) {
  if ((await stat(resolve(output, name))).isFile()) files.add(name.split(sep).join('/'))
}
const read = (file) => readFile(resolve(output, file), 'utf8')
const home = await read('index.html')
const base = home.match(/href="([^"]*\/)islet\.svg"/)?.[1]
assert(base, 'Missing base path')
const local = 'https://preview.invalid'
const pages = new Map()
const codeLinks = new Map()
const references = []
const external = new Set()
const errors = []
const warn = (file, s) => errors.push(file + '  ' + s)
const siteMap = await read('sitemap.xml')
const meta = { zh: 0, en: 0 }
const api = JSON.parse(await readFile('src/data/api.json', 'utf8'))
const namedMethods = api.reduce((n, p) => n + p.members.length, 0)
const version = JSON.parse(await readFile('package.json', 'utf8')).version
const slug = (file) => base + file.replace(/index\.html$/, '')
function visit(node, fn) {
  if (node.attrs) fn(node.tagName, Object.fromEntries(node.attrs.map((a) => [a.name, a.value])))
  for (const child of node.childNodes || []) visit(child, fn)
}
const localLinks = new Set()
for (const file of files) {
  if (file.endsWith('.map') || file.includes('node_modules') || file.startsWith('.openai/'))
    warn(file, 'unexpected output')
  if (!['.html', '.js', '.json', '.css', '.xml', '.svg', '.wasm'].includes(extname(file))) continue
  const body = await read(file)
  if (
    /(?:[a-z]:[\\/]+(?:users|documents and settings)[\\/]|\/home\/[^/\s]+\/\.cargo|appgprj_[a-z0-9]{32}|github_pat_[\w]{20,}|gh[pousr]_[\w]{30,}|-----BEGIN (?:OPENSSH |RSA )?PRIVATE KEY-----)/i.test(
      body,
    )
  )
    warn(file, 'possible local build path or credential')
  if (file.endsWith('.css')) {
    for (const entry of body.matchAll(/url\(["']?([^'")\s]+)["']?\)/g)) references.push([file, entry[1]])
  }
  if (!file.endsWith('.html')) continue
  const ids = new Set()
  pages.set(file, ids)
  let headings = 0,
    lang = '',
    canonical = '',
    alternates = [],
    title = false,
    description = false
  visit(parse(body), (tag, attrs) => {
    if (attrs.id) {
      if (ids.has(attrs.id)) warn(file, 'duplicate id ' + attrs.id)
      ids.add(attrs.id)
    }
    if (tag === 'html') lang = attrs.lang
    if (tag === 'h1') headings++
    if (tag === 'a' && attrs.href?.startsWith('../../api/')) {
      if (!codeLinks.has(file)) codeLinks.set(file, new Set())
      codeLinks.get(file).add(attrs.href)
    }
    if (tag === 'title') title = true
    if (tag === 'meta' && attrs.name === 'description' && attrs.content) description = true
    if (tag === 'link' && attrs.rel === 'canonical') canonical = attrs.href
    if (tag === 'link' && attrs.rel === 'alternate') alternates.push(attrs.hreflang)
    if (tag === 'img' && attrs.alt === undefined) warn(file, 'missing image alternative')
    for (const attr of ['href', 'src', 'data-index', 'data-module', 'poster']) {
      if (attrs[attr] != null) references.push([file, attrs[attr]])
    }
    if (attrs.property === 'og:image') references.push([file, new URL(attrs.content).pathname])
  })
  if (!title || !description || headings !== 1 || !ids.has('main'))
    warn(file, 'title, description, H1 or main landmark')
  if (!canonical || !['en', 'zh-Hans', 'x-default'].every((v) => alternates.includes(v)))
    warn(file, 'canonical or alternate languages')
  const locale = file.split('/')[0]
  if (locale === 'en' || locale === 'zh') {
    meta[locale]++
    if (lang !== (locale === 'zh' ? 'zh-Hans' : 'en')) warn(file, 'language tag')
    if (!files.has((locale === 'en' ? 'zh' : 'en') + file.slice(2))) warn(file, 'missing translation')
    if (!siteMap.includes('<loc>' + canonical + '</loc>')) warn(file, 'missing from sitemap')
    if (new URL(canonical).pathname !== slug(file)) warn(file, 'canonical has wrong base')
  }
}
// Check destinations, not sentence order or how often a translated chapter names a type.
for (const [file, links] of codeLinks) {
  const alternate = (file.startsWith('en/') ? 'zh' : 'en') + file.slice(2)
  for (const link of links) {
    if (!codeLinks.get(alternate)?.has(link)) warn(alternate, 'missing reference ' + link)
  }
}
for (const locale of ['en', 'zh']) {
  const index = JSON.parse(await read('search-' + locale + '.json'))
  const indexed = new Set()
  for (const item of index) {
    if (!item.url.startsWith(base + locale + '/') || !item.title || !item.group)
      warn('search-' + locale, item.url)
    references.push(['search-' + locale + '.json', item.url])
    indexed.add(decodeURIComponent(item.url))
  }
  for (const item of api) {
    const path = locale + '/api/' + item.key + '/index.html'
    const ids = pages.get(path)
    if (!ids || !indexed.has(slug(path))) warn(path, 'missing definition or search entry')
    for (const { name } of item.members) {
      const id = 'method-' + name
      if (!ids?.has(id) || !indexed.has(slug(path) + '#' + id)) warn(path, 'unindexed member ' + name)
    }
  }
  console.log(locale, meta[locale], 'pages,', index.length, 'search targets')
}
for (const [from, href] of references) {
  if (href.startsWith('data:')) continue
  if (!href) {
    warn(from, 'empty link')
    continue
  }
  const url = new URL(href, local + slug(from))
  if (url.origin !== local) {
    if (url.protocol !== 'https:') warn(from, 'unexpected protocol ' + url.protocol)
    external.add(url.href)
    continue
  }
  const path = decodeURIComponent(url.pathname)
  if (!path.startsWith(base)) {
    warn(from, 'outside base ' + href)
    continue
  }
  const target = path.slice(base.length) + (path.endsWith('/') ? 'index.html' : '')
  if (!files.has(target)) {
    warn(from, 'missing ' + target + ' from ' + href)
    continue
  }
  if (url.hash && pages.has(target) && !pages.get(target).has(decodeURIComponent(url.hash.slice(1))))
    warn(from, 'fragment ' + href)
  localLinks.add(url.href)
}
const project = resolve(process.env.ISLET_REPO || '..')
const gitPrefix = 'https://github.com/streetartist/Islet/'
const sdk = await stat(resolve(project, 'islet-ui/Cargo.toml')).catch(() => null)
if (sdk) {
  const normalized = async (file) => (await readFile(file, 'utf8')).replaceAll('\r\n', '\n').trimEnd()
  for (const [snippet, original] of [
    ['src/examples/native.rs', 'web-demo/src/native.rs'],
    ['src/examples/lagoon.hlsl', 'islet-ui/examples/gallery/lagoon.hlsl'],
    ['public/islet.svg', 'docs/assets/islet.svg'],
  ]) {
    assert.equal(
      await normalized(snippet),
      await normalized(resolve(project, original)),
      'Outdated ' + snippet,
    )
  }
  const lines = new Map()
  for (const link of external) {
    if (!link.startsWith(gitPrefix)) continue
    const path = new URL(link).pathname.match(/\/(?:blob|tree)\/main\/(.+)$/)?.[1]
    if (!path) continue
    const website = path.startsWith('website/')
    const folder = website ? process.cwd() : project
    const file = resolve(folder, decodeURIComponent(website ? path.slice(8) : path))
    if (relative(folder, file).startsWith('..') || !(await stat(file).catch(() => null))) {
      warn('Source', link)
      continue
    }
    const range = new URL(link).hash.match(/^#L(\d+)(?:-L(\d+))?$/)
    if (!range) continue
    if (!lines.has(file)) lines.set(file, (await normalized(file)).split('\n').length)
    const first = Number(range[1]),
      last = Number(range[2] ?? range[1])
    if (first < 1 || last < first || last > lines.get(file)) warn('Source lines', link)
  }
}
const wasm = await readFile(resolve(output, 'islet.wasm'))
const demo = await WebAssembly.instantiate(wasm, {})
assert.equal(demo.instance.exports.end_row(4999750, 250), 100000)
for (const lang of ['en', 'zh']) {
  const file = await readFile(resolve(output, 'share-' + lang + '.png'))
  assert.equal(file.readUInt32BE(16), 1200)
  assert.equal(file.readUInt32BE(20), 630)
}
assert.equal(meta.zh, meta.en)
assert(meta.en > api.length)
if (errors.length) {
  console.error([...new Set(errors)].slice(0, 30).join('\n'))
  throw Error(errors.length + ' static validation errors')
}
console.log(
  'Islet ' + version + ' at ' + base,
  pages.size,
  'HTML files,',
  localLinks.size,
  'local destinations,',
  api.length,
  'API entries,',
  namedMethods,
  'associated items',
)
