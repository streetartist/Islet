import { webGL, software } from './lagoon'

interface Core {
  memory: WebAssembly.Memory
  move_sun(x: number, y: number): void
  uniforms(a: number, b: number, t: number): number
  start_article(): void
  add_word(advance: number): void
  prepare_article(line: number): void
  reflow(w: number, h: number, x: number, y: number, iw: number, ih: number): number
  page_count(): number
  start_of(page: number): number
  coordinates(): number
  first_row(offset: number, height: number): number
  end_row(offset: number, height: number): number
}
const $ = <T extends HTMLElement = HTMLElement>(q: string) => document.querySelector<T>(q)!
const lang = document.documentElement.dataset.lang
const zh = lang === 'zh'
const tr = (a: string, b: string) => (zh ? a : b)
const motion = matchMedia('(prefers-reduced-motion: reduce)')
const area = $('.lab')
const tabs = Array.from(document.querySelectorAll<HTMLButtonElement>('.lab [role=tab]'))
let current = 0
const setups = [sky, article, list]
const refresh = new Map<number, () => void>()
let core: Core
function switchTo(index: number, share = false) {
  current = index
  if (share && location.hash !== '#' + tabs[index].id) {
    // A copied URL should reopen this example without adding a history entry for each arrow key.
    history.replaceState(history.state, '', '#' + tabs[index].id)
  }
  tabs.forEach((tab, i) => {
    tab.tabIndex = i === index ? 0 : -1
    tab.setAttribute('aria-selected', String(i === index))
    document.getElementById(tab.getAttribute('aria-controls')!)!.hidden = i !== index
  })
  if (!core) return
  if (!refresh.has(index)) refresh.set(index, setups[index]())
  refresh.get(index)!()
}
tabs.forEach((tab, i) => {
  tab.onclick = () => switchTo(i, true)
  tab.onkeydown = (e) => {
    const keys: Record<string, number> = {
      ArrowRight: i + 1,
      ArrowLeft: i - 1,
      Home: 0,
      End: tabs.length - 1,
    }
    if (!(e.key in keys)) return
    e.preventDefault()
    const target = (keys[e.key] + tabs.length) % tabs.length
    switchTo(target, true)
    tabs[target].focus()
  }
})

function openLinkedDemo() {
  const i = tabs.findIndex((tab) => '#' + tab.id === location.hash)
  if (i !== -1) switchTo(i)
}
openLinkedDemo()
window.addEventListener('hashchange', openLinkedDemo)

function drag(target: HTMLElement, move: (dx: number, dy: number) => void) {
  let x = 0,
    y = 0
  target.onpointerdown = (e) => {
    if (e.button !== 0 || !e.isPrimary) return
    target.setPointerCapture(e.pointerId)
    x = e.clientX
    y = e.clientY
  }
  target.onpointermove = (e) => {
    if (!target.hasPointerCapture(e.pointerId)) return
    move(e.clientX - x, e.clientY - y)
    x = e.clientX
    y = e.clientY
  }
  target.onkeydown = (e) => {
    const keys: Record<string, [number, number]> = {
      ArrowLeft: [-1, 0],
      ArrowRight: [1, 0],
      ArrowUp: [0, -1],
      ArrowDown: [0, 1],
    }
    if (!(e.key in keys)) return
    const [dx, dy] = keys[e.key]
    e.preventDefault()
    move(dx * (e.shiftKey ? 28 : 8), dy * (e.shiftKey ? 28 : 8))
  }
}
const clamp = (n: number, min: number, max: number) => Math.max(min, Math.min(n, max))
function sky() {
  const box = $('.lagoon')
  let canvas = $<HTMLCanvasElement>('.lagoon canvas')
  let paint = webGL(canvas)
  if (!paint) {
    const plain = canvas.cloneNode() as HTMLCanvasElement
    canvas.replaceWith(plain)
    canvas = plain
    paint = software(canvas)
    box.dataset.renderer = 'canvas'
  } else box.dataset.renderer = 'webgl'
  const pause = $<HTMLButtonElement>('#pause-motion')
  const colors = Array.from(document.querySelectorAll<HTMLButtonElement>('[data-palette]'))
  let visible = false,
    playing = !motion.matches,
    queued = 0,
    last = 0,
    clock = 0
  let x = 0.68,
    y = 0.36,
    palette = 2,
    old = 2,
    start = -1000
  function schedule() {
    if (!queued && visible && current === 0 && !document.hidden) queued = requestAnimationFrame(frame)
  }
  function frame(now: number) {
    queued = 0
    if (!visible || current !== 0 || document.hidden) return
    const elapsed = now - last
    const blend = motion.matches ? 1 : clamp((now - start) / 520, 0, 1)
    if (elapsed < 30 && playing && blend === 1) {
      schedule()
      return
    }
    if (playing) clock += clamp(elapsed, 0, 90) * 0.001
    last = now
    const p = core.uniforms(old, palette, blend)
    paint!(clock, new Float32Array(core.memory.buffer, p, 16))
    if (playing || blend < 1) schedule()
  }
  function setSun(nx: number, ny: number) {
    x = clamp(nx, 0.08, 0.92)
    y = clamp(ny, 0.13, 0.51)
    core.move_sun(x, y)
    schedule()
  }
  function resize() {
    if (current !== 0 || !canvas.clientWidth) return
    const scale = Math.min(devicePixelRatio || 1, 1.6)
    canvas.width = Math.round(canvas.clientWidth * scale)
    canvas.height = Math.round(canvas.clientHeight * scale)
    schedule()
  }
  drag(canvas, (dx, dy) => setSun(x + dx / canvas.clientWidth, y + dy / canvas.clientHeight))
  canvas.addEventListener('pointerdown', (e) => {
    if (e.button === 0 && e.isPrimary) setSun(e.offsetX / canvas.clientWidth, e.offsetY / canvas.clientHeight)
  })
  canvas.addEventListener('webglcontextlost', (e) => e.preventDefault())
  canvas.addEventListener('webglcontextrestored', () => {
    const restored = webGL(canvas)
    if (restored) {
      paint = restored
      schedule()
    }
  })
  function syncPause() {
    const label = playing ? tr('暂停动画', 'Pause animation') : tr('播放动画', 'Play animation')
    pause.setAttribute('aria-label', label)
    pause.title = label
    pause.querySelector('path')!.setAttribute('d', playing ? 'M8 4v16m8-16v16' : 'M6 3.5 20 12 6 20.5z')
    schedule()
  }
  syncPause()
  pause.onclick = () => {
    playing = !playing
    syncPause()
  }
  motion.addEventListener('change', () => {
    playing = !motion.matches
    syncPause()
  })
  colors.forEach(
    (button) =>
      (button.onclick = () => {
        const next = Number(button.dataset.palette)
        if (next === palette) return
        colors.forEach((b) => b.setAttribute('aria-pressed', String(b === button)))
        old = palette
        palette = next
        start = performance.now()
        $('.landscape-heading strong').textContent = button.title
        schedule()
      }),
  )
  $('[data-sun-reset]').onclick = () => {
    setSun(0.68, 0.36)
    colors[0].click()
  }
  new ResizeObserver(resize).observe(box)
  new IntersectionObserver(([e]) => {
    visible = e.isIntersecting
    schedule()
  }).observe(box)
  document.addEventListener('visibilitychange', schedule)
  return resize
}

function article() {
  const paper = $('.page-paper')
  const canvas = $<HTMLCanvasElement>('.page-paper canvas')
  const ctx = canvas.getContext('2d')!
  const figure = $('.figure')
  const body = $('[data-article]').textContent!
  // Keep trailing punctuation with the preceding ideograph. Latin words
  // include their trailing space so the browser supplies all font advances.
  const tokens = (zh ? body.match(/.[。？，、！；：”]*/gu) : body.match(/\S+\s*/g))!
  const pager = $<HTMLButtonElement>('[data-flow-next]')
  let page = 0,
    count = 1
  let w = 0,
    h = 0,
    iw = 0,
    ih = 0,
    x = 0.54,
    y = 0.47,
    size = 16,
    line = 28
  function draw() {
    if (current !== 1 || w <= 0 || h <= 0) return
    const left = (w - iw) * x,
      top = (h - ih) * y
    figure.style.transform = `translate3d(${left}px,${top}px,0)`
    const n = core.reflow(w, h, left + iw * 0.094, top + ih * 0.012, iw * 0.86, ih * 0.977)
    count = core.page_count()
    page = clamp(page, 0, Math.max(count - 1, 0))
    const first = core.start_of(page),
      last = core.start_of(page + 1)
    pager.hidden = count < 2
    const label = page + 1 < count ? tr('下页', 'Next') : tr('首页', 'First')
    pager.textContent = `${page + 1} / ${count} · ${label}`
    const positions = new Float32Array(core.memory.buffer, core.coordinates(), 2 * n)
    ctx.clearRect(0, 0, w, h)
    ctx.fillStyle = getComputedStyle(document.body).getPropertyValue('--body').trim()
    for (let i = first; i < last; i++)
      ctx.fillText(tokens[i], positions[i * 2], positions[i * 2 + 1] + line * 0.51)
  }
  function prepare() {
    if (current !== 1 || !paper.clientWidth) return
    w = paper.clientWidth
    h = paper.clientHeight
    const scale = Math.min(3, devicePixelRatio || 1)
    iw = Math.min(w * (w < 410 ? 0.52 : 0.45), h * 1.1, 265)
    ih = (iw * 2) / 3
    figure.style.width = iw + 'px'
    canvas.width = Math.round(w * scale)
    canvas.height = Math.round(h * scale)
    ctx.setTransform(scale, 0, 0, scale, 0, 0)
    size = w < 380 ? 15 : 16
    line = w < 380 ? 24 : 27
    ctx.font = `${size}px ${getComputedStyle(document.body).fontFamily}`
    ctx.textBaseline = 'middle'
    core.start_article()
    for (const word of tokens) core.add_word(ctx.measureText(word).width + (zh ? 0.55 : 0))
    core.prepare_article(line)
    draw()
  }
  drag(figure, (dx, dy) => {
    x = clamp(x + dx / (w - iw), 0, 1)
    y = clamp(y + dy / (h - ih), 0, 1)
    draw()
  })
  pager.onclick = () => {
    page = (page + 1) % count
    draw()
  }
  const reset = () => {
    x = 0.54
    y = 0.47
    page = 0
    draw()
  }
  figure.ondblclick = reset
  figure.onclick = (e) => {
    if (e.detail === 0) reset()
  }
  $('[data-flow-reset]').onclick = reset
  new ResizeObserver(prepare).observe(paper)
  document.fonts.ready.then(prepare)
  document.addEventListener('islet:theme', draw)
  return prepare
}

function list() {
  const view = $('.viewport')
  const plane = $('.plane')
  const nodes = new Map<number, HTMLElement>()
  function draw() {
    if (current !== 2 || !view.clientHeight) return
    const offset = view.scrollTop,
      h = view.clientHeight
    const first = core.first_row(offset, h),
      end = core.end_row(offset, h)
    for (const [i, row] of nodes) {
      if (i < first || i >= end) {
        row.remove()
        nodes.delete(i)
      }
    }
    for (let i = first; i < end; i++) {
      if (nodes.has(i)) continue
      const row = document.createElement('div')
      row.setAttribute('role', 'listitem')
      row.setAttribute('aria-setsize', '100000')
      row.setAttribute('aria-posinset', String(i + 1))
      row.style.transform = `translateY(${i * 50}px)`
      const colors = document.createElement('span')
      const hue = (i * 137.50776405) % 360
      for (const [angle, l] of [
        [0, 22],
        [102, 72],
        [49, 59],
        [-28, 18],
      ]) {
        const swatch = document.createElement('i')
        swatch.style.background = `hsl(${hue + angle} 68% ${l}%)`
        colors.append(swatch)
      }
      const detail = document.createElement('samp')
      detail.textContent = `${Math.round(hue)}°`
      row.append(colors, tr('色板 ', 'Palette ') + String(i + 1).padStart(6, '0'), detail)
      plane.insertBefore(row, nodes.get(i + 1) ?? null)
      nodes.set(i, row)
    }
    $('[data-span]').textContent = `${first + 1} – ${end} / 100,000`
    $('[data-total]').textContent = zh ? `已构建 ${nodes.size} 行` : `${nodes.size} rows built`
  }
  view.addEventListener('scroll', draw, { passive: true })
  new ResizeObserver(draw).observe(view)
  document.querySelectorAll<HTMLButtonElement>('[data-jump]').forEach(
    (b) =>
      (b.onclick = () => {
        const k = b.dataset.jump
        view.scrollTop =
          k === 'first' ? 0 : k === 'last' ? view.scrollHeight : (view.scrollHeight - view.clientHeight) / 2
        draw()
      }),
  )
  return draw
}
async function start() {
  try {
    const response = await fetch(area.dataset.module!)
    if (!response.ok) throw Error('Missing module')
    const result = await WebAssembly.instantiate(await response.arrayBuffer(), {})
    core = result.instance.exports as unknown as Core
    switchTo(current)
    area.dataset.ready = 'true'
  } catch (error) {
    console.warn('Demo unavailable', error)
    area.dataset.ready = 'false'
    $('.lab-note span').textContent = tr(
      '交互示例暂时无法加载，仍可查阅 Rust 代码和原生示例。',
      'Demo unavailable. Rust snippets and native examples are still available.',
    )
  }
}
const observer = new IntersectionObserver(
  (entries) => {
    if (entries.some((e) => e.isIntersecting)) {
      observer.disconnect()
      void start()
    }
  },
  { rootMargin: '600px' },
)
observer.observe(area)
