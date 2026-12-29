import data from '../data/api.json'
import topics from '../data/guide-map.json'
import annotations from '../data/member-notes.json'
import { chapters } from './book'
import { locales, url, type Lang } from './site'

type Labels = Record<Lang, string>
const purpose: Record<string, Labels & { guide: string }> = topics
const notes: Record<string, Labels> = annotations
export interface Member {
  name: string
  code: string
  src: string
  note?: string
}
export interface Item {
  name: string
  key: string
  kind: string
  module: string
  code: string
  src: string
  members: Member[]
}
export const items: Item[] = data
export const belongsToHost = (p: Item, member?: Member) =>
  p.module === 'win' || (member?.src.startsWith('win/') ?? false)
export const nameOf = (p: Item) => p.name + (p.kind === 'macro' ? '!' : '')
export const pathOf = (p: Item) => 'api/' + p.key
export const apiUrl = (lang: Lang, p: Item, member?: string) =>
  url(lang, pathOf(p)) + (member ? '#method-' + member : '')
export const qualified = (p: Item) => 'islet_ui::' + (p.module ? p.module + '::' : '') + nameOf(p)
export const guideFor = (p: Item) => purpose[p.key].guide
export const summary = (p: Item, lang: Lang) => purpose[p.key][lang]
export const about = (p: Item, m: Member, lang: Lang) => notes[p.key + '.' + m.name][lang]
export const apiCount = items.length
export const memberCount = items.reduce((total, p) => total + p.members.length, 0)

const ranked = [
  'Widget',
  'Scope',
  'Element',
  'Signal',
  'Window',
  'RichText',
  'Paragraph',
  'Theme',
  'Scene',
  'Shader',
]
function priority(a: Item) {
  const i = ranked.indexOf(a.name)
  return i >= 0 ? i : a.kind === 'fn' || a.kind === 'macro' ? 200 : 100
}
const cache = new Map<Lang, ReturnType<typeof build>>()
function build(lang: Lang) {
  return chapters(lang).flatMap((guide) => {
    const entries = items
      .filter((p) => guideFor(p) === guide.slug)
      .sort((a, b) => priority(a) - priority(b) || nameOf(a).localeCompare(nameOf(b), 'en'))
    return entries.length ? [{ guide, entries }] : []
  })
}
export function groups(lang: Lang) {
  if (!cache.has(lang)) cache.set(lang, build(lang))
  return cache.get(lang)!
}

function validate(records: Record<string, Labels>, expected: string[]) {
  const missing = new Set(expected)
  if (missing.size !== expected.length) throw Error('Duplicate API identifier')
  for (const [key, labels] of Object.entries(records)) {
    if (!missing.delete(key)) throw Error('Orphan API note ' + key)
    for (const lang of locales) {
      if (!labels[lang]?.trim()) throw Error('Missing ' + lang + ' usage note for ' + key)
    }
  }
  if (missing.size > 0) throw Error('Missing API notes for ' + [...missing].join(', '))
}
validate(
  purpose,
  items.map((p) => p.key),
)
validate(
  notes,
  items.flatMap((p) => p.members.map((m) => p.key + '.' + m.name)),
)
for (const lang of locales) {
  if (groups(lang).flatMap((g) => g.entries).length !== items.length)
    throw Error('Incomplete API index in ' + lang)
}
