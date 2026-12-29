import { chromium } from 'playwright-core'
import { createServer } from 'node:http'
import { readFile, stat } from 'node:fs/promises'
import { extname, resolve, sep } from 'node:path'

export function launchBrowser() {
  const file = process.env.ISLET_CHROME
  return chromium.launch({
    headless: true,
    ...(file ? { executablePath: file } : { channel: 'chrome' }),
    args: ['--disable-background-timer-throttling'],
  })
}

// Serve only the finished static build on loopback, including a project subpath.
export async function serve() {
  const root = resolve('dist')
  const home = await readFile(resolve(root, 'index.html'), 'utf8')
  const path = home.match(/href="([^"]*\/)islet\.svg"/)?.[1]
  if (!path) throw Error('Missing site base path')
  const types = {
    '.html': 'text/html; charset=utf-8',
    '.js': 'text/javascript; charset=utf-8',
    '.css': 'text/css; charset=utf-8',
    '.json': 'application/json; charset=utf-8',
    '.svg': 'image/svg+xml',
    '.png': 'image/png',
    '.wasm': 'application/wasm',
    '.webp': 'image/webp',
    '.woff2': 'font/woff2',
    '.xml': 'application/xml',
  }
  const server = createServer(async (req, res) => {
    try {
      const url = new URL(req.url, 'http://localhost/')
      const local = decodeURIComponent(url.pathname)
      if (!local.startsWith(path)) throw Error()
      let file = resolve(root, local.slice(path.length))
      if (file !== root && !file.startsWith(root + sep)) throw Error()
      if ((await stat(file)).isDirectory()) file = resolve(file, 'index.html')
      const bytes = await readFile(file)
      res.setHeader('Content-Type', types[extname(file)] || 'application/octet-stream')
      res.end(bytes)
    } catch {
      res.writeHead(404).end()
    }
  })
  await new Promise((ok, fail) => server.once('error', fail).listen(0, '127.0.0.1', ok))
  return { base: 'http://127.0.0.1:' + server.address().port + path, close: () => server.close() }
}
