// Keep a single table in the document. On narrow pages, CSS places the row title
// above its values. Reuse the localized headers without duplicating spoken labels.
type Node = {
  type: string
  tagName?: string
  value?: string
  properties?: Record<string, unknown>
  children?: Node[]
}

const textOf = (node: Node): string => node.value ?? node.children?.map(textOf).join('') ?? ''
const elements = (node: Node, tag: string) => node.children?.filter((n) => n.tagName === tag) ?? []
function element(tagName: string, properties: Record<string, unknown>, children: Node[]): Node {
  return { type: 'element', tagName, properties, children }
}
function role(node: Node, role: string) {
  node.properties = { ...node.properties, role }
}

function adapt(table: Node) {
  const head = elements(table, 'thead')[0]
  const body = elements(table, 'tbody')[0]
  if (!head || !body) return table
  const row = elements(head, 'tr')[0]
  if (!row) return table
  const headers = elements(row, 'th')
  if (headers.length < 2) return table
  const wrapper = element('div', { className: ['table-scroll'], 'data-columns': headers.length }, [table])
  if (headers.length === 2) return wrapper

  // Restate table roles because grid display can drop native semantics in some browsers.
  role(table, 'table')
  role(head, 'rowgroup')
  role(row, 'row')
  role(body, 'rowgroup')
  for (const h of headers) {
    role(h, 'columnheader')
    h.properties!.scope = 'col'
  }
  const titles = headers.map(textOf)
  for (const r of elements(body, 'tr')) {
    role(r, 'row')
    for (const [i, cell] of elements(r, 'td').entries()) {
      role(cell, 'cell')
      if (i === 0) continue
      const label = element('span', { className: ['cell-label'], ariaHidden: 'true' }, [
        { type: 'text', value: titles[i] },
      ])
      cell.children = [label, element('span', { className: ['cell-value'] }, cell.children ?? [])]
    }
  }
  return wrapper
}
export function guideTables() {
  return (root: Node) => {
    function walk(parent: Node) {
      if (!parent.children) return
      parent.children = parent.children.map((child) => {
        if (child.tagName === 'table') return adapt(child)
        walk(child)
        return child
      })
    }
    walk(root)
  }
}
