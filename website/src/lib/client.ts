const root = document.documentElement
const isZh = root.dataset.lang === 'zh'
const pick = (zh: string, en: string) => (isZh ? zh : en)
const one = <T extends HTMLElement = HTMLElement>(selector: string) => document.querySelector<T>(selector)!
const menu = one('.menu-toggle')
const nav = one('#top-links')
const locale = one('.locale-toggle')
const langList = one('#languages')
const theme = one('.theme-toggle')
const save = (key: string, value: string) => {
  try {
    localStorage.setItem('islet.' + key, value)
  } catch {}
}
function openMenu(show = false) {
  menu.setAttribute('aria-expanded', String(show))
  nav.classList.toggle('open', show)
}
function showLocales(show = false) {
  locale.setAttribute('aria-expanded', String(show))
  langList.hidden = !show
}
menu.addEventListener('click', () => {
  showLocales()
  openMenu(!nav.classList.contains('open'))
})
locale.addEventListener('click', () => {
  openMenu()
  showLocales(langList.hidden)
})
theme.addEventListener('click', () => {
  const value = root.dataset.theme === 'dark' ? 'light' : 'dark'
  root.dataset.theme = value
  save('theme', value)
  document.dispatchEvent(new Event('islet:theme'))
})
function closePanels(e: Event) {
  const el = e.target
  if (!(el instanceof Element)) return
  if (!el.closest('.locale')) showLocales()
  if (!el.closest('#top-links,.menu-toggle')) openMenu()
}
document.addEventListener('click', closePanels)
document.addEventListener('focusin', closePanels)
document.querySelectorAll<HTMLAnchorElement>('[data-set-lang]').forEach((a) => {
  a.addEventListener('click', () => {
    save('locale', a.dataset.setLang!)
    const href = new URL(a.href)
    // Map translated heading slugs by position. API anchors are language-independent.
    const headings = Array.from(document.querySelectorAll<HTMLElement>('.article-body h2[id]'))
    const i = headings.findIndex((h) => '#' + encodeURIComponent(h.id) === location.hash)
    href.hash = i < 0 ? location.hash : 'part-' + (i + 1)
    href.search = location.search
    a.href = href.href
  })
})
const shortcut = one('[data-shortcut]')
if (/Mac|iPad|iPhone/.test(navigator.userAgent)) shortcut.textContent = '⌘ K'
const trigger = one('.find')
trigger.setAttribute('aria-label', trigger.getAttribute('aria-label') + ' ' + shortcut.textContent)

const dialog = one<HTMLDialogElement>('#doc-search')
const input = dialog.querySelector('input')!
const results = one('#results')
const info = one('#search-info')
type Entry = { title: string; url: string; text: string; group: string; keywords?: string }
type RecordIndex = { entry: Entry; name: string; category: string; body: string }
let index: RecordIndex[] = []
let entries: Entry[] = []
let selection = 0
const initial = results.innerHTML
let pending: Promise<void> | null = null
function select(index: number, scroll = false) {
  const items = Array.from(results.querySelectorAll('a'))
  if (!items.length) {
    input.removeAttribute('aria-activedescendant')
    return
  }
  selection = (index + items.length) % items.length
  items.forEach((item, i) => {
    item.id = 'result-' + i
    item.tabIndex = -1
    item.setAttribute('aria-selected', String(i === selection))
  })
  input.setAttribute('aria-activedescendant', items[selection].id)
  if (scroll) items[selection].scrollIntoView({ block: 'nearest' })
}
function normalized(value: string) {
  return value
    .toLowerCase()
    .normalize('NFKC')
    .replace(/([\w!])\.(?=[a-z_])/g, '$1::')
    .replace(/\(\)$/, '')
}
function search() {
  const q = normalized(input.value.trim())
    .replace(/^(?:islet_ui::)?(?:win::)?(?=[a-z_]\w*)/, '')
    .replace(/^\.(?=[a-z_])/, '')
    .slice(0, 96)
  if (!q) {
    info.textContent = pick('常用入口', 'Quick links')
    results.innerHTML = initial
    select(0)
    return
  }
  if (!entries.length) {
    results.replaceChildren()
    input.removeAttribute('aria-activedescendant')
    info.textContent = pick('正在载入搜索索引…', 'Loading search index…')
    return
  }
  const words = q.split(/\s+/)
  const scored = index
    .map(({ entry, name, category, body }) => {
      let score =
        name === q
          ? 1000
          : name.startsWith(q)
            ? 350
            : name.endsWith('::' + q)
              ? 310
              : name.includes(q)
                ? 200
                : 0
      for (const word of words) {
        if (name.includes(word)) score += 35
        else if (category.includes(word)) score += 12
        else if (body.includes(word)) score += 5
        else return { entry, score: 0 }
      }
      return { entry, score }
    })
    .filter((r) => r.score > 0)
    .sort((a, b) => b.score - a.score)
    .slice(0, 24)
  info.textContent = scored.length
    ? pick('搜索结果', 'Search results')
    : pick('没有匹配项。试试「布局」、Signal 或 Shader。', 'No results. Try “layout”, Signal or Shader.')
  results.replaceChildren()
  for (const { entry } of scored) {
    const item = document.createElement('a')
    item.href = entry.url
    item.setAttribute('role', 'option')
    item.textContent = entry.title
    const small = document.createElement('small')
    const first = Math.max(0, normalized(entry.text).indexOf(words[0]) - 20)
    small.textContent =
      entry.group + (entry.text ? ' · ' + (first ? '…' : '') + entry.text.slice(first, first + 120) : '')
    item.append(small)
    results.append(item)
  }
  results.scrollTop = 0
  select(0)
}
function loadSearch() {
  if (!pending)
    pending = fetch(dialog.dataset.index!)
      .then((res) => {
        if (!res.ok) throw Error()
        return res.json()
      })
      .then((data) => {
        entries = data
        index = entries.map((entry) => ({
          entry,
          name: normalized(entry.title),
          category: normalized(entry.group + ' ' + (entry.keywords || '')),
          body: normalized(entry.text),
        }))
        search()
      })
      .catch(() => {
        pending = null
        info.textContent = pick(
          '暂时无法读取索引，重新打开搜索可重试。',
          'Could not load the index. Reopen search to retry.',
        )
      })
}
function openSearch() {
  openMenu()
  showLocales()
  dialog.showModal()
  input.focus()
  input.select()
  search()
  loadSearch()
}
document.querySelectorAll('[data-search]').forEach((el) => el.addEventListener('click', openSearch))
input.addEventListener('input', search)
dialog.addEventListener('click', (e) => {
  if (e.target === dialog) {
    const box = dialog.getBoundingClientRect()
    if (e.clientX < box.left || e.clientX > box.right || e.clientY < box.top || e.clientY > box.bottom)
      dialog.close()
  }
})
results.addEventListener('click', (e) => {
  if ((e.target as Element).closest('a')) dialog.close()
})
results.addEventListener('pointermove', (e) => {
  const a = (e.target as Element).closest('a')
  if (a && a.getAttribute('aria-selected') !== 'true') select(Array.from(results.children).indexOf(a))
})
document.addEventListener('keydown', (e) => {
  if (e.isComposing || e.defaultPrevented) return
  if (dialog.open) {
    if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
      select(selection + (e.key === 'ArrowDown' ? 1 : -1), true)
      e.preventDefault()
    } else if (e.key === 'Enter' && e.target === input) {
      results.querySelector<HTMLAnchorElement>('[aria-selected=true]')?.click()
      e.preventDefault()
    }
    return
  }
  if (document.querySelector('dialog[open]')) return
  const editing = (e.target as Element)?.closest('input,textarea,[contenteditable=true],select')
  if (
    ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') ||
    (!editing && e.key === '/' && !e.altKey && !e.metaKey && !e.ctrlKey)
  ) {
    e.preventDefault()
    openSearch()
  }
  if (e.key === 'Escape') {
    if (!langList.hidden) {
      showLocales()
      locale.focus()
    }
    if (nav.classList.contains('open')) {
      openMenu()
      menu.focus()
    }
  }
})
const copyLabel = pick('复制代码', 'Copy code')
const copiedLabel = pick('已复制', 'Copied')
document.querySelectorAll<HTMLElement>('.article-body pre, .api-content pre').forEach((pre) => {
  if (pre.closest('.snippet') || pre.hasAttribute('data-no-copy')) return
  const wrapper = document.createElement('div')
  wrapper.className = 'snippet'
  const button = document.createElement('button')
  button.type = 'button'
  button.setAttribute('data-copy', '')
  button.setAttribute('aria-label', copyLabel)
  button.title = copyLabel
  button.innerHTML =
    '<svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7" aria-hidden="true"><rect x="8" y="8" width="13" height="13" rx="2"/><path d="M4 16H3V5a2 2 0 0 1 2-2h11v1"/></svg>'
  pre.parentNode!.insertBefore(wrapper, pre)
  wrapper.append(pre, button)
})
document.querySelectorAll<HTMLButtonElement>('[data-copy]').forEach((button) => {
  let timeout = 0
  button.onclick = async () => {
    const listing = button.closest('.play-code,.snippet')
    const raw = listing?.querySelector('pre')?.textContent
    const text = listing?.classList.contains('play-code')
      ? raw?.replace(/^\t+/gm, (indent) => '    '.repeat(indent.length))
      : raw
    if (!text) return
    const result = one('#feedback')
    try {
      if (!navigator.clipboard) throw Error()
      await navigator.clipboard.writeText(text.trimEnd())
      button.dataset.done = copiedLabel
      button.setAttribute('aria-label', copiedLabel)
      result.textContent = copiedLabel
    } catch {
      const range = document.createRange()
      range.selectNodeContents(button.closest('.play-code,.snippet')!.querySelector('pre')!)
      const selection = window.getSelection()
      selection?.removeAllRanges()
      selection?.addRange(range)
      button.dataset.done = pick('请手动复制', 'Copy selection')
      result.textContent = button.dataset.done
    }
    clearTimeout(timeout)
    timeout = window.setTimeout(() => {
      delete button.dataset.done
      button.setAttribute('aria-label', copyLabel)
      result.textContent = ''
    }, 1600)
  }
})
export {}
