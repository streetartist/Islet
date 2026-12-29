import data from '../data/api.json'
import type { Item } from './api'

type Target = { item: Item; member?: string }
const names = new Map((data as Item[]).map((item) => [item.name + (item.kind === 'macro' ? '!' : ''), item]))

// Restrict shorthand to receivers used consistently by the guide and native examples.
// Do not guess what a field, a parameter, or an unqualified lowercase word means.
export function apiTarget(code: string, owner?: Item): Target | undefined {
  const name = code
    .trim()
    .replace(/^islet_ui::/, '')
    .replace(/^win::/, '')
    .replace(/^cx\./, 'Scope::')
    .replace(/^scene\./, 'Scene::')
  const token = name.replace(/\([^()]*\)$/, '').replace(/^([A-Z]\w*)<\w+>$/, '$1')
  if (owner && token !== name && owner.members.some((m) => m.name === token))
    return { item: owner, member: token }

  const match = /^([A-Za-z_][\w]*!?)(?:::(\w+))?$/.exec(token)
  if (!match || (token === code && /^[a-z_]\w*$/.test(token))) return
  const item = names.get(match[1])
  if (!item) {
    if (/^(?:islet_ui|win)::/.test(code)) throw Error('Missing API item ' + code)
    return
  }
  const member = match[2]
  if (!member) return { item }
  if (item.members.some((m) => m.name === member)) return { item, member }
  // Variant and field declarations live in the type signature.
  if (new RegExp('(?:^|\\s)' + member + '(?:\\s|[,:({])').test(item.code)) return { item }
  throw Error('Missing member in API reference ' + token)
}

// Only process inline code in prose. An authored link always wins, and repeated
// mentions in the same section stay plain so paragraphs remain easy to scan.
type Node = { type: string; value?: string; url?: string; children?: Node[] }
export function guideLinks() {
  return (root: Node) => {
    const seen = new Set<string>()
    function walk(node: Node) {
      if (node.type === 'heading') {
        seen.clear()
        return
      }
      if (!node.children || node.type === 'link' || node.type === 'linkReference') return
      node.children = node.children.map((child) => {
        if (child.type !== 'inlineCode') {
          walk(child)
          return child
        }
        const target = apiTarget(child.value ?? '')
        if (!target) return child
        const url = '../../api/' + target.item.key + '/' + (target.member ? '#method-' + target.member : '')
        if (seen.has(url)) return child
        seen.add(url)
        return { type: 'link', url, children: [child] }
      })
    }
    walk(root)
  }
}

// Backtick spans in the bilingual notes are author-controlled. Require named
// methods and qualified paths to resolve at build time as the framework changes.
export function explain(text: string, owner: Item) {
  const parts = text.split('`')
  if (parts.length % 2 !== 1) throw Error('Unclosed code span on ' + owner.name)
  return parts.map((value, i) => {
    const code = i % 2 === 1
    const target = code ? apiTarget(value, owner) : undefined
    if (code && !target && /::|\(\)$/.test(value))
      throw Error('Unknown API link ' + owner.name + ' / ' + value)
    return { value, code, target }
  })
}
