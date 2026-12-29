const sidebar = document.querySelector<HTMLElement>('.book-nav')!
const toc = document.querySelector<HTMLElement>('.book-toc')!
const navTrigger = document.querySelector<HTMLButtonElement>('[data-doc-open]')!
const tocTrigger = document.querySelector<HTMLButtonElement>('[data-toc-open]')!
const overlay = document.querySelector<HTMLElement>('.mobile-shade')!
const selected = sidebar.querySelector('a[aria-current]') as HTMLElement | null
if (selected) {
  const item = selected.getBoundingClientRect()
  const pane = sidebar.getBoundingClientRect()
  if (item.bottom > pane.bottom - 60) sidebar.scrollTop += item.top - pane.top - pane.height * 0.42
}
const controls = [
  [navTrigger, sidebar],
  [tocTrigger, toc],
] as const
function show(panel?: HTMLElement) {
  controls.forEach(([button, drawer]) => {
    drawer.classList.toggle('open', drawer === panel)
    button.setAttribute('aria-expanded', String(panel === drawer))
  })
  overlay.hidden = !panel
  document.body.classList.toggle('drawer-open', !!panel)
  if (panel)
    requestAnimationFrame(() => {
      const target =
        panel.querySelector<HTMLElement>('[aria-current]') || panel.querySelector<HTMLElement>('a')
      target?.focus()
    })
}
controls.forEach(([button, panel]) => {
  button.onclick = () => show(panel.classList.contains('open') ? undefined : panel)
  panel.addEventListener('click', (e) => {
    if ((e.target as Element).closest('a')) show()
  })
})
overlay.onclick = () => show()
document.addEventListener('keydown', (e) => {
  if (overlay.hidden) return
  if (e.key === 'Escape') {
    const button = sidebar.classList.contains('open') ? navTrigger : tocTrigger
    show()
    button.focus()
  }
})
document.addEventListener('focusin', (e) => {
  if (!overlay.hidden && !(e.target as Element).closest('.book-toc,.book-nav,.mobile-nav')) show()
})
const all = [...document.querySelectorAll<HTMLHeadingElement>('.article-body h2[id]')]
const anchors = [...toc.querySelectorAll('a')]
function update() {
  let i = 0
  for (let j = 1; j < all.length; j++) if (all[j].getBoundingClientRect().top < 166) i = j
  if (window.innerHeight + window.scrollY >= document.documentElement.scrollHeight - 10) i = all.length - 1
  anchors.forEach((a, n) => {
    if (i === n) a.setAttribute('aria-current', 'location')
    else a.removeAttribute('aria-current')
  })
}
let queued = false
addEventListener(
  'scroll',
  () => {
    if (!queued) {
      queued = true
      requestAnimationFrame(() => {
        queued = false
        update()
      })
    }
  },
  { passive: true },
)
update()
if (/^#part-\d+$/.test(location.hash)) {
  const section = all[Number(location.hash.slice(6)) - 1]
  if (section) {
    history.replaceState(null, '', '#' + encodeURIComponent(section.id))
    section.scrollIntoView()
  }
}
for (const heading of all) {
  const a = document.createElement('a')
  a.href = '#' + encodeURIComponent(heading.id)
  a.className = 'heading-anchor'
  a.textContent = '#'
  a.setAttribute('aria-label', heading.textContent || '')
  heading.append(a)
}
document.querySelectorAll('.article-body table').forEach((table) => {
  const box = document.createElement('div')
  box.className = 'table-scroll'
  box.tabIndex = 0
  table.parentNode!.insertBefore(box, table)
  box.append(table)
})
export {}
