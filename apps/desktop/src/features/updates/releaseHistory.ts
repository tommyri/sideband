// Bundle the reviewed files with the app. Browsing history needs no updater or network.
const files = import.meta.glob<string>('../../../../../docs/releases/[0-9]*.md', {
  query: '?raw',
  import: 'default',
  eager: true,
})

export function readRelease(path: string, source: string) {
  const version = path.split('/').pop()!.replace(/\.md$/, '')
  const [title, date, ...blocks] = source.trim().split(/\r?\n\r?\n/)
  if (!title?.startsWith('# ') || !date || !Number.isFinite(Date.parse(date)) || !blocks.length) {
    throw new Error(`Expected a release headline, date and sections in ${path}`)
  }
  const sections = []
  for (let i = 0; i < blocks.length; i += 2) {
    const heading = blocks[i]
    const bullets = blocks[i + 1]?.split(/\r?\n/)
    if (!heading?.startsWith('## ') || !bullets?.every((line) => line.startsWith('- '))) {
      throw new Error(`Expected a section heading and bullets in ${path}`)
    }
    sections.push({ heading: heading.slice(3), changes: bullets.map((line) => line.slice(2)) })
  }
  return { version, title: title.slice(2), date, sections }
}

export const releaseHistory = Object.entries(files)
  .map(([path, source]) => readRelease(path, source))
  .sort(
    (a, b) =>
      Date.parse(b.date) - Date.parse(a.date) ||
      b.version.localeCompare(a.version, 'en', { numeric: true }),
  )
