// Run after npm run build. The default server serves the static files on loopback only.
import assert from 'node:assert/strict'
import { launchBrowser, serve } from './browser.mjs'
import { createRequire } from 'node:module'
const local = process.env.ISLET_SITE ? null : await serve()
const base = process.env.ISLET_SITE || local.base
const axe = createRequire(import.meta.url).resolve('axe-core/axe.min.js')
const browser = await launchBrowser()
const failures = new Set()
const short = (msg) => String(msg).replace(/\s+/g, ' ').slice(0, 235)
const coverage = new Set()
const checks = new Set()

function report(msg) {
  failures.add(short(msg))
}
async function context(lang, width, dark) {
  const page = await browser.newPage({
    viewport: { width, height: 860 },
    locale: lang === 'zh' ? 'zh-CN' : lang,
    reducedMotion: 'reduce',
    permissions: ['clipboard-read', 'clipboard-write'],
  })
  page.on('pageerror', (err) => report(page.url() + ' ' + err.message))
  page.on('response', (r) => {
    if (r.status() >= 400) report(r.status() + ' ' + r.url())
  })
  page.setDefaultTimeout(local ? 6000 : 15000)
  if (!local) page.setDefaultNavigationTimeout(45000)
  if (dark)
    await page.addInitScript(() => {
      if (!localStorage.getItem('islet.theme')) localStorage.setItem('islet.theme', 'dark')
    })
  return page
}
async function checkView(page) {
  const size = await page.evaluate(async () => {
    await document.fonts.ready
    return [innerWidth, document.documentElement.scrollWidth]
  })
  if (size[1] > size[0] + 1) report('Sideways overflow ' + page.url() + ' ' + size)
}
async function visit(page, path) {
  const target = new URL(path, base).href
  const response = await page.goto(target, { waitUntil: 'load' })
  assert.ok(response.ok(), response.status() + ' ' + target)
  await checkView(page)
  coverage.add(path)
}
async function audit(page, where) {
  if (process.env.SKIP_AXE) return
  if (!(await page.evaluate(() => !!window.axe))) await page.addScriptTag({ path: axe })
  const issues = await page.evaluate(async () => {
    const result = await window.axe.run(document, {
      runOnly: { type: 'tag', values: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'] },
    })
    return result.violations.map((v) => [
      v.id,
      v.nodes.length,
      v.nodes[0].target.join(' '),
      v.nodes[0].failureSummary,
    ])
  })
  checks.add(where)
  for (const [id, n, target, detail] of issues)
    report(where + ' ' + id + ' × ' + n + ' ' + target + ' ' + detail)
}
async function run(page, lang, width) {
  const side = width < 861
  const path = (name) => lang + '/' + name
  const loc = (q) => page.locator(q)
  const key = (k) => page.keyboard.press(k)
  const click = (q) => loc(q).first().click()
  const clipboard = () => page.evaluate(() => navigator.clipboard.readText())
  const badge = lang + ' ' + width + ' '
  await visit(page, path(''))
  await loc('#lab[data-ready="true"]').waitFor()
  await audit(page, badge + 'home')
  await click('#tab-flow')
  assert.equal(new URL(page.url()).hash, '#tab-flow')
  await page.reload({ waitUntil: 'load' })
  await loc('#lab[data-ready="true"]').waitFor()
  assert.equal(await loc('#tab-flow').getAttribute('aria-selected'), 'true')
  await loc('.figure').waitFor()
  const moved = await loc('.figure').evaluate((el) => el.style.transform)
  await loc('.figure').press('ArrowRight')
  await page.waitForFunction((old) => document.querySelector('.figure').style.transform !== old, moved)
  if (await loc('[data-flow-next]').isVisible()) {
    await click('[data-flow-next]')
    assert.match(await loc('[data-flow-next]').innerText(), /2\s*\//)
    await click('[data-flow-reset]')
  }
  await audit(page, badge + 'flow')
  await loc('#tab-flow').press('ArrowRight')
  assert.equal(new URL(page.url()).hash, '#tab-rows')
  await click('[data-jump=last]')
  await page.waitForFunction(() => document.querySelector('.plane').textContent.includes('100000'))
  assert.ok((await loc('.plane>div').count()) <= 15)
  await audit(page, badge + 'rows')
  await click('#tab-lagoon')
  await click('.swatches button:nth-child(3)')
  await click('#panel-lagoon [data-copy]')
  await loc('#panel-lagoon [data-done]').waitFor()
  assert.match(await clipboard(), /Shader::new/)
  await click('[data-style=square]')
  assert.equal(await loc('#desk-demo').getAttribute('data-corners'), 'square')
  await click('[data-style=round]')
  await checkView(page)
  await click('.theme-toggle')
  const theme = await loc('html').getAttribute('data-theme')
  await key('Control+k')
  const input = loc('#doc-search input')
  await input.fill('islet_ui::win::Window::run()')
  await page.waitForFunction(() => document.querySelector('#results a')?.textContent.includes('Window::run'))
  await input.fill('Signal.get')
  await loc('#results a[aria-selected=true]').first().waitFor()
  assert.match(await loc('#results a').first().innerText(), /Signal::get/)
  await audit(page, badge + 'dialog')
  await key('ArrowDown')
  await key('ArrowUp')
  await key('Enter')
  await page.waitForURL('**/api/struct-signal/#method-get')
  assert.equal(await loc('html').getAttribute('data-theme'), theme)
  await click('#method-get [data-copy]')
  await loc('#method-get [data-done]').waitFor()
  assert.match(await clipboard(), /fn get\(/)
  await click('#method-get .ref-detail-note a')
  await page.waitForURL('**/api/struct-signal/#method-with')
  await loc('#member-query').fill('islet_ui::Signal::toggle()')
  assert.equal(await loc('.ref-member:visible').count(), 1)
  await loc('#member-query').fill('no_such_method')
  await click('[data-clear]')
  assert.ok((await loc('.ref-member:visible').count()) > 1)
  await click('.ref-sample summary')
  assert.match(await loc('.ref-sample pre').innerText(), /Signal::new/)
  await audit(page, badge + 'signal')
  await click('#method-get .ref-usage')
  await page.waitForURL('**/guide/testing/#*')
  await loc('.chapter-apis a[href*="struct-signal"]').waitFor()
  await visit(page, path('api/'))
  await click('[data-scope=core]')
  assert.equal(await loc('.ref-row[data-scope-root=host]:visible').count(), 0)
  await loc('#api-query').fill('Image.decode_thumbnail')
  assert.ok(await loc('.ref-message').isVisible())
  await click('[data-scope=host]')
  assert.ok(await loc('.ref-related a[href$="#method-decode_thumbnail"]').isVisible())
  await click('.ref-related a[href$="#method-decode_thumbnail"]')
  await loc('#method-decode_thumbnail .ref-backend').waitFor()
  await visit(page, path('api/'))
  await audit(page, badge + 'api')
  await loc('#api-query').fill('RowHeights.visible')
  await loc('#api-query').press('Enter')
  await page.waitForURL('**/api/struct-rowheights/#method-visible')
  assert.ok((await loc('.api-content pre a').count()) > 0)
  await visit(page, path('guide/start/'))
  await loc('.article-body a[href$="struct-scope/#method-state"] code').first().waitFor()
  if (side) {
    await click('[data-doc-open]')
    await loc('.book-nav.open').waitFor()
    await key('Escape')
    await click('[data-toc-open]')
  }
  await click('#book-toc a:nth-of-type(2)')
  await page.waitForFunction(() => !!location.hash)
  assert.ok(
    await loc('.article-body h2')
      .nth(1)
      .evaluate((el) => el.getBoundingClientRect().top >= 65),
  )
  await click('.article-body [data-copy]')
  await loc('.article-body [data-done]').first().waitFor()
  assert.match(await clipboard(), /rustc/)
  await audit(page, badge + 'article')
  await click('.locale-toggle')
  const other = lang === 'en' ? 'zh' : 'en'
  await click('[data-set-lang="' + other + '"]')
  await page.waitForURL('**/' + other + '/guide/start/**')
  await page.waitForFunction(() => {
    const heading = document.querySelectorAll('.article-body h2')[1]
    return heading && decodeURIComponent(location.hash.slice(1)) === heading.id
  })
  await visit(page, path('examples/'))
  await click('[data-area=windows]')
  assert.equal(await loc('.example:visible').count(), 3)
  await click('#desk [data-thumb]:nth-child(2)')
  await click('#desk [data-open]')
  await loc('#image-viewer[open]').waitFor()
  await key('ArrowRight')
  assert.match(await loc('.viewer-main').getAttribute('src'), /desk-square\.webp/)
  await audit(page, badge + 'viewer')
  await key('Escape')
  await click('#desk [data-copy]')
  await loc('#desk [data-done]').waitFor()
  assert.match(await clipboard(), /--example desk/)
  await click('[data-area=all]')
  await click('#lab [data-copy]')
  await loc('#lab [data-done]').waitFor()
  assert.equal(
    await clipboard(),
    'cargo run --locked --release -p islet-web-demo --example lab' + (lang === 'zh' ? ' -- --zh' : ''),
  )
  await click('#starter [data-copy]')
  await loc('#starter [data-done]').waitFor()
  assert.equal(await clipboard(), 'cargo run --locked --release -p islet-starter')
  await audit(page, badge + 'examples')
  await key('/')
  await input.fill(lang === 'en' ? 'reflow' : '绕排')
  await loc('#results a').first().waitFor()
  await key('Escape')
  for (const route of [
    'tutorial/',
    'tutorial/mix/',
    'guide/',
    'api/struct-element/',
    'guide/shaders/',
    'guide/controls/',
    'guide/performance/',
  ]) {
    await visit(page, path(route))
    if (['guide/performance/', 'guide/controls/'].includes(route)) {
      const table = loc('.table-scroll').first()
      assert.ok(await table.evaluate((el) => el.scrollWidth <= el.clientWidth + 1))
      assert.equal(await table.locator('.cell-label').first().isVisible(), width < 600)
      await audit(page, badge + route)
    }
    if (['tutorial/', 'api/struct-element/', 'guide/'].includes(route)) await audit(page, badge + route)
  }
  console.log(badge + 'interaction checks passed')
}
try {
  const root = await context('en', 1280, false)
  await visit(root, '')
  await root.waitForURL('**/en/')
  await root.close()
  for (const [lang, width, dark] of [
    ['zh', 1360, false],
    ['en', 390, true],
  ]) {
    const page = await context(lang, width, dark)
    try {
      await run(page, lang, width)
    } catch (e) {
      console.error(lang, width, e.stack)
      report('Interrupted ' + lang + ' ' + width + ' ' + e.message)
    } finally {
      await page.close()
    }
  }
  for (const [lang, width, dark] of [
    ['en', 320, false],
    ['zh', 390, true],
    ['en', 820, false],
    ['zh', 1024, true],
    ['en', 1536, false],
  ]) {
    const page = await context(lang, width, dark)
    for (const path of [
      '',
      'guide/',
      'guide/start/',
      'tutorial/',
      'tutorial/polish/',
      'examples/',
      'api/',
      'api/struct-element/',
      'guide/performance/',
      'guide/controls/',
      'guide/typography/',
    ]) {
      await visit(page, lang + '/' + path)
    }
    await page.close()
  }
} finally {
  await browser.close()
  local?.close()
}
console.log('Visited', coverage.size, 'routes, ran', checks.size, 'axe audits')
for (const issue of failures) console.error(issue)
assert.equal(failures.size, 0, 'Browser checks failed')
