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
const modes = list<HTMLButtonElement>('.ref-modes button')
const params = new URLSearchParams(location.search)
let scope = modes.find((button) => button.dataset.scope === params.get('scope'))?.dataset.scope || 'all'
const terms = (s: string) =>
  normal(s)
    .replace(/^(?:islet_ui::)?(?:win::)?/, '')
    .replace(/[.:()\s]+/g, ' ')
    .trim()
function setupIndex(input: HTMLInputElement) {
  const total = select('#api-matches')!
  const items = list('.ref-group').map((group) => {
    const label = copy(group.querySelector('h2')!)
    const nav = select('[data-cat="' + group.id + '"]')!
    const rows = list('.ref-row', group).map((row) => {
      const anchor = row.querySelector('a')!
      const name = copy(anchor.querySelector('b')!)
      const words = [name, label, ...Array.from(anchor.querySelectorAll('span,small'), copy)].join(' ')
      const core = (row.dataset.core || '').split(' ').filter(Boolean)
      const host = (row.dataset.host || '').split(' ').filter(Boolean)
      const byScope = { core, host, all: [...core, ...host] }
      const box = document.createElement('div')
      box.className = 'ref-related'
      row.append(box)
      return { name, words, row, box, anchor, byScope }
    })
    return { group, nav, rows }
  })
  return () => {
    const q = terms(input.value)
    const words = q.split(' ')
    for (const button of modes) button.setAttribute('aria-pressed', String(scope === button.dataset.scope))
    let count = 0
    for (const item of items) {
      let visible = false
      for (const { name, words: body, row, box, anchor, byScope } of item.rows) {
        box.replaceChildren()
        const methods = scope === 'core' ? byScope.core : scope === 'host' ? byScope.host : byScope.all
        const included = scope === 'all' || scope === row.dataset.scopeRoot
        const extensions = !included && methods.length > 0 && words.every((w) => body.includes(w))
        const matched = extensions
          ? methods
          : q
            ? methods.filter((method) => {
                const path = name + ' ' + method.toLowerCase()
                return (
                  words.every((w) => path.includes(w)) && words.some((w) => method.toLowerCase().includes(w))
                )
              })
            : []
        row.hidden = matched.length === 0 && (!included || !words.every((w) => body.includes(w)))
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
    total.textContent = q || scope !== 'all' ? String(count) : ''
    empty!.hidden = count > 0
  }
}
function setupMember(input: HTMLInputElement) {
  const entries = list<HTMLAnchorElement>('.ref-anchors a').map((a) => {
    const target = document.getElementById(a.hash.slice(1))!
    const body = terms(
      [
        copy(target.querySelector('h3')!),
        copy(target.querySelector('pre')!),
        copy(target.querySelector('p')!),
      ].join(' '),
    )
    return { a, target, body }
  })
  return () => {
    const owner = copy(select('.ref-detail h1')!).split(/\s+/).pop()
    const query = terms(input.value).split(' ')
    if (query.length > 1 && query[0] === owner) query.shift()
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
  const query = params.get('q')
  if (query) search.value = query.slice(0, 96)
  filter()
  const update = () => {
    filter()
    const address = new URL(location.href)
    address.hash = ''
    if (scope !== 'all') address.searchParams.set('scope', scope)
    else address.searchParams.delete('scope')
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
  modes.forEach((button) => {
    button.onclick = () => {
      scope = button.dataset.scope || 'all'
      update()
    }
  })
  search.addEventListener('input', update)
  search.addEventListener('keydown', (e) => {
    if (e.isComposing || e.key !== 'Enter') return
    e.preventDefault()
    if (index) {
      const rows = list('.ref-row:not([hidden])')
      const q = terms(index.value)
      const type = rows.find((row) => copy(row.querySelector('b')!) === q)
      const exact = rows.flatMap((row) =>
        list<HTMLAnchorElement>('.ref-related a', row).filter(
          (a) => copy(row.querySelector('b')!) + ' ' + copy(a) === q,
        ),
      )
      const first = rows[0]
      const destination =
        type?.querySelector('a') ||
        exact[0] ||
        first?.querySelector<HTMLAnchorElement>('.ref-related a') ||
        first?.querySelector('a')
      destination?.click()
    } else select<HTMLAnchorElement>('.ref-anchors a:not([hidden])')?.click()
  })
  clear!.onclick = () => {
    scope = 'all'
    search.value = ''
    update()
    search.focus()
  }
  const reveal = () => {
    const target = document.getElementById(location.hash.slice(1))
    if (!target?.hidden) return
    search.value = ''
    scope = 'all'
    filter()
    const address = new URL(location.href)
    address.searchParams.delete('scope')
    address.searchParams.delete('q')
    history.replaceState(null, '', address)
    target.scrollIntoView()
  }
  addEventListener('hashchange', reveal)
  reveal()
}
const active = select('.ref-side a[aria-current]')
if (active && active.offsetTop > innerHeight - 160) {
  const aside = select('.ref-side')!
  aside.scrollTop = active.offsetTop - aside.clientHeight / 2
}
export {}
