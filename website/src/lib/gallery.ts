const dialog = document.querySelector<HTMLDialogElement>('#image-viewer')!
const image = dialog.querySelector<HTMLImageElement>('.viewer-main')!
const caption = dialog.querySelector('figcaption')!
const choices = dialog.querySelector<HTMLElement>('.example-thumbs')!
const filters = Array.from(document.querySelectorAll<HTMLButtonElement>('[data-area]'))
const entries = Array.from(document.querySelectorAll<HTMLElement>('.example'))
let selected: HTMLAnchorElement[] = []
function filter(id: string) {
  filters.forEach((button) => button.setAttribute('aria-pressed', String(button.dataset.area === id)))
  entries.forEach((entry) => (entry.hidden = id !== 'all' && entry.dataset.category !== id))
}
filters.forEach(
  (button) =>
    (button.onclick = () => {
      filter(button.dataset.area!)
      if (location.hash) history.replaceState(null, '', location.pathname + location.search)
    }),
)
addEventListener('hashchange', () => {
  const target = document.getElementById(location.hash.slice(1))
  if (!target?.hidden) return
  filter('all')
  target.scrollIntoView()
})
function choose(anchor: HTMLAnchorElement, group: HTMLAnchorElement[]) {
  const img = anchor.querySelector('img')!
  group.forEach((a) => {
    if (a === anchor) a.setAttribute('aria-current', 'true')
    else a.removeAttribute('aria-current')
  })
  const entry = anchor.closest('.example')!
  const opener = entry.querySelector<HTMLAnchorElement>('[data-open]')!
  const preview = opener.querySelector('img')!
  opener.href = anchor.href
  preview.src = img.src
  preview.alt = img.alt
  preview.width = Number(img.getAttribute('width'))
  preview.height = Number(img.getAttribute('height'))
  if (dialog.open) {
    image.src = preview.src
    caption.textContent = image.alt = preview.alt
    Array.from(choices.children).forEach((a, i) => {
      if (i === group.indexOf(anchor)) a.setAttribute('aria-current', 'true')
      else a.removeAttribute('aria-current')
    })
  }
}
entries.forEach((entry) => {
  const open = entry.querySelector<HTMLAnchorElement>('[data-open]')!
  const thumbs = Array.from(entry.querySelectorAll<HTMLAnchorElement>('[data-thumb]'))
  thumbs.forEach(
    (a) =>
      (a.onclick = (e) => {
        if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return
        e.preventDefault()
        choose(a, thumbs)
      }),
  )
  open.onclick = (e) => {
    if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return
    e.preventDefault()
    selected = thumbs
    const current = open.querySelector('img')!
    image.src = current.src
    caption.textContent = image.alt = current.alt
    choices.replaceChildren()
    choices.hidden = !thumbs.length
    thumbs.forEach((a) => {
      const button = document.createElement('button')
      const img = a.querySelector('img')!
      button.type = 'button'
      button.append(img.cloneNode(true))
      button.title = img.alt
      if (a.hasAttribute('aria-current')) button.setAttribute('aria-current', 'true')
      button.onclick = () => choose(a, thumbs)
      choices.append(button)
    })
    dialog.showModal()
  }
})
dialog.querySelector<HTMLButtonElement>('.viewer-close')!.onclick = () => dialog.close()
dialog.addEventListener('click', (e) => {
  if (e.target === dialog) dialog.close()
})
dialog.addEventListener('keydown', (e) => {
  if (!['ArrowLeft', 'ArrowRight'].includes(e.key) || !selected.length) return
  e.preventDefault()
  const index = selected.findIndex((a) => a.hasAttribute('aria-current'))
  const next = (index + (e.key === 'ArrowRight' ? 1 : -1) + selected.length) % selected.length
  choose(selected[next], selected)
  ;(choices.children[next] as HTMLButtonElement).focus()
})
export {}
