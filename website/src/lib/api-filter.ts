const select = <T extends HTMLElement = HTMLElement>(css: string) => document.querySelector<T>(css)
const list = <T extends HTMLElement = HTMLElement>(css: string, root: Element | Document = document) =>
  Array.from(root.querySelectorAll<T>(css))
const index = select<HTMLInputElement>('#api-query')
const member = select<HTMLInputElement>('#member-query')
const search = index || member
const empty = select('.ref-message')
const clear = select('button[data-clear]')
const normal = (v: string) => v.trim().normalize('NFKC').toLowerCase()
const copy = (node: Element) => normal(node.textContent || '')
const isZh = document.documentElement.dataset.lang === 'zh'
function setupIndex(input: HTMLInputElement) {
  const total = select('#api-matches')!
  const items = list('.ref-group').map((group) => {
    const label = copy(group.querySelector('h2')!)
    const nav = select('[data-cat="' + group.id + '"]')!
    const rows = list('.ref-row', group).map((row) => {
      const anchor = row.querySelector('a')!
      const name = copy(anchor.querySelector('b')!)
      const words = [name, label, ...Array.from(anchor.querySelectorAll('span,small'), copy)].join(' ')
      const methods = (row.dataset.members || '').split(' ').filter(Boolean)
      const box = document.createElement('div')
      box.className = 'ref-related'
      row.append(box)
      return { name, words, row, box, anchor, methods }
    })
    return { group, nav, rows }
  })
  return () => {
    const q = normal(input.value)
      .replace(/(?:islet_ui|win)::/g, '')
      .replace(/[.:()\s]+/g, ' ')
      .trim()
    const words = q.split(' ')
    let count = 0
    for (const item of items) {
      let visible = false
      for (const { name, words: body, row, box, anchor, methods } of item.rows) {
        box.replaceChildren()
        const matched = q
          ? methods.filter((method) => {
              const path = name + ' ' + method.toLowerCase()
              return (
                words.every((w) => path.includes(w)) && words.some((w) => method.toLowerCase().includes(w))
              )
            })
          : []
        row.hidden = matched.length === 0 && !words.every((w) => body.includes(w))
        if (row.hidden) continue
        visible = true
        count++
        for (const method of matched) {
          const link = document.createElement('a')
          link.textContent = method
          link.href = anchor.href + '#method-' + method
          box.append(link)
        }
      }
      item.group.hidden = !visible
      item.nav.hidden = !visible
    }
    total.textContent = q ? String(count) : ''
    empty!.hidden = count > 0
  }
}
function setupMember(input: HTMLInputElement) {
  const entries = list<HTMLAnchorElement>('.ref-anchors a').map((a) => {
    const target = document.getElementById(a.hash.slice(1))!
    const body = copy(target)
    return { a, target, body }
  })
  return () => {
    const query = normal(input.value).split(/\s+/)
    let visible = 0
    for (const { target, a, body } of entries) {
      target.hidden = a.hidden = !query.every((w) => body.includes(w))
      if (!target.hidden) visible++
    }
    empty!.hidden = visible > 0
    const count = select('.ref-member-title h2 span')!
    count.textContent = String(visible)
    count.setAttribute('aria-label', isZh ? visible + ' 项' : visible + ' items')
  }
}
if (search) {
  const filter = index ? setupIndex(index) : setupMember(search)
  const query = new URLSearchParams(location.search).get('q')
  if (query) search.value = query.slice(0, 96)
  filter()
  const update = () => {
    filter()
    const address = new URL(location.href)
    address.hash = ''
    if (search.value) address.searchParams.set('q', search.value)
    else address.searchParams.delete('q')
    history.replaceState(null, '', address)
    if (
      index &&
      index.getBoundingClientRect().top <=
        parseInt(getComputedStyle(document.documentElement).getPropertyValue('--header')) + 25
    )
      document.querySelector('.ref-finder')?.scrollIntoView({ block: 'start' })
  }
  search.addEventListener('input', update)
  search.addEventListener('keydown', (e) => {
    if (e.isComposing || e.key !== 'Enter') return
    e.preventDefault()
    if (index) {
      const rows = list('.ref-row:not([hidden])')
      const target = rows.find((row) => copy(row.querySelector('b')!) === normal(index.value)) || rows[0]
      ;(target?.querySelector<HTMLAnchorElement>('.ref-related a') || target?.querySelector('a'))?.click()
    } else select<HTMLAnchorElement>('.ref-anchors a:not([hidden])')?.click()
  })
  clear!.onclick = () => {
    search.value = ''
    update()
    search.focus()
  }
  addEventListener('hashchange', () => {
    const target = document.getElementById(location.hash.slice(1))
    if (!target?.hidden) return
    search.value = ''
    filter()
    history.replaceState(null, '', location.pathname + location.hash)
    target.scrollIntoView()
  })
}
const active = select('.ref-side a[aria-current]')
if (active && active.offsetTop > innerHeight - 160) {
  const aside = select('.ref-side')!
  aside.scrollTop = active.offsetTop - aside.clientHeight / 2
}
export {}
