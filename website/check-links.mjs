// Checks every link inside the built site, anchors included. Run it after `astro build`.
import { readFileSync, readdirSync, existsSync } from 'node:fs'
import path from 'node:path'

const dist = path.join(import.meta.dirname, 'dist')
const pages = readdirSync(dist, { recursive: true }).filter((file) => file.endsWith('.html'))
const read = (file) => readFileSync(path.join(dist, file), 'utf8')
const bad = []
for (const page of pages) {
  for (const [, href] of read(page).matchAll(/href="([^"]+)"/g)) {
    const url = new URL(href, `https://site.test/${page.replace(/index\.html$/, '')}`)
    if (url.origin !== 'https://site.test') continue
    const file = url.pathname.endsWith('/') ? `${url.pathname}index.html` : url.pathname
    if (!existsSync(path.join(dist, file))) bad.push(`${page}: ${href}`)
    else if (url.hash && !read(file).includes(`id="${decodeURIComponent(url.hash.slice(1))}"`)) bad.push(`${page}: ${href}`)
  }
}
if (bad.length) {
  console.error(bad.join('\n'))
  process.exit(1)
}
console.log(`Links are good on ${pages.length} pages`)
