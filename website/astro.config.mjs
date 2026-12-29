import { defineConfig } from 'astro/config'
import { guideTables } from './src/lib/guide-tables.ts'
import { guideLinks } from './src/lib/api-links.ts'

export default defineConfig({
  site: process.env.SITE_ORIGIN || 'https://streetartist.github.io',
  base: process.env.BASE_PATH || '/',
  output: 'static',
  trailingSlash: 'ignore',
  devToolbar: { enabled: false },
  build: { format: 'directory' },
  markdown: {
    remarkPlugins: [guideLinks],
    rehypePlugins: [guideTables],
    shikiConfig: {
      themes: { light: 'github-light', dark: 'github-dark' },
      wrap: false,
    },
  },
})
