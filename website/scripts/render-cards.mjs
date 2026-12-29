// Start npm run dev first, then optionally set ISLET_SITE to the preview URL.
import { launchBrowser } from './browser.mjs'
const base = process.env.ISLET_SITE || 'http://127.0.0.1:4321/'
const browser = await launchBrowser()
try {
  for (const language of ['zh', 'en']) {
    const page = await browser.newPage({
      viewport: { width: 1200, height: 630 },
      locale: language,
      reducedMotion: 'reduce',
    })
    const result = await page.goto(new URL(language + '/', base).href)
    if (!result.ok()) throw Error('Could not load ' + language)
    await page.addStyleTag({
      content: `
      body{margin:0}
      .topbar,footer, .release,.hero-actions, .home-split,.timings,.learn,.home-features,.lab{display:none!important}
      .hero .hero-inner{height:630px;min-height:630px;padding:0}
      .hero .art{width:65%;right:-7%}
      .hero .brand{font-size:40px;gap:14px;margin-bottom:8px}
      .hero .brand img{width:59px}
      .hero h1{font-size:69px;line-height:1.12;padding:0}
      html[lang=zh-Hans] .hero-inner h1{font-size:66px;line-height:1.22}
      .hero .pitch p{max-width:488px;font-size:22px!important;line-height:1.68!important}
      html[lang=zh-Hans] .hero .pitch p{width:496px!important;max-width:none!important;text-wrap:pretty!important}
    `,
    })
    await page.evaluate(async () => {
      document.querySelector('.pitch').prepend(document.querySelector('.brand').cloneNode(true))
      await document.fonts.ready
      await Promise.all([...document.querySelectorAll('.hero img')].map((el) => el.decode()))
    })
    const file = 'public/share-' + language + '.png'
    await page.screenshot({ path: file, animations: 'disabled' })
    console.log(file)
    await page.close()
  }
} finally {
  await browser.close()
}
