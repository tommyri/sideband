// Checks that the docs are true: every example builds and draws, every quoted
// step matches its file, every link leads somewhere and nothing is left out.
//   node check/docs.mjs
import { execFile } from 'node:child_process'
import { existsSync, globSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join, relative, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { open } from './room.mjs'

const docs = resolve(dirname(fileURLToPath(import.meta.url)), '..'), kit = join(docs, '..'), root = join(kit, '../..')
const out = join(kit, '.local/docs-check'), problems = [], pages = globSync('**/*.md', { cwd: docs }).sort()
const bad = (at, why) => problems.push(`${at}: ${why}`)
const flat = (s) => s.split('\n').map((l) => l.trim()).filter(Boolean)
rmSync(out, { recursive: true, force: true }); mkdirSync(out, { recursive: true })

// ---------- Examples
const types = readFileSync(join(kit, 'sdk/sideband.d.ts'), 'utf8')
const names = [...types.matchAll(/^export (?:function|type|interface) (\w+)/gm)].map((m) => m[1])
const real = [...types.matchAll(/^export function (\w+)/gm)].map((m) => m[1])
const uses = (code) => real.filter((n) => new RegExp(`(?<![\\w.'])${n}(?=[\\s(>/,])|<${n}\\b`).test(code))
const bring = (code) => `import { ${[...new Set(['app', ...uses(code)])].join(', ')} } from 'sideband'\n`
const around = `const data = {
  dishes: list({ name: text({ max: 60 }) }),
  seats: list({ doing: text() }, { perMember: 1 }),
  strokes: list({ line: ink() }),
  closes: value(moment(), { starts: null }),
  score: value(number(), { starts: 0 }),
}
`
const look = '{ dishes, seats, strokes, closes, score, me, members, size, keep }'
const made = []
function example(kind, code, at) {
  let whole
  if (kind === 'app') whole = code
  else if (kind === 'data') whole = `${bring(`${code} Text `)}${code}\napp({ name: 'Example', data, round: { every: 'day' }, room: () => <Text>Hi</Text> })`
  else if (kind === 'view') whole = `${bring(around + code)}${around}app({ name: 'Example', data, posts: true, room: (${look}) => (${code}) })`
  else if (kind === 'body') whole = `${bring(around + code)}${around}app({ name: 'Example', data, posts: true, room: (${look}) => {\n${code}\n} })`
  else if (kind === 'part') whole = `${bring(around + code)}${around}app({ name: 'Example', data, ${/posts:/.test(code) ? '' : 'posts: true,'}\n${code}\n${/round:/.test(code) ? '' : "round: { every: 'manual' },"} })`
  else return bad(at, `don't know how to check “${kind}”`)
  const folder = join(out, `${made.length}`)
  mkdirSync(folder); writeFileSync(join(folder, 'app.tsx'), whole); made.push({ folder, at })
}
for (const page of pages) {
  const text = readFileSync(join(docs, page), 'utf8')
  for (const m of text.matchAll(/^( *)```(\w+)(?: (\S+))?\n([\s\S]*?)^ *```$/gm)) {
    const at = `${page}:${text.slice(0, m.index).split('\n').length}`, [, , lang, what, code] = m
    if (what?.startsWith('guides/')) {
      const file = [what, `${what}.tsx`].map((f) => join(docs, f)).find(existsSync)
      if (!file) { bad(at, `there is no ${what}`); continue }
      const lines = flat(readFileSync(file, 'utf8')).join('\n')
      for (const piece of code.split('…')) if (piece.trim() && !lines.includes(flat(piece).join('\n'))) bad(at, `isn't what ${what} says`)
    } else if (lang === 'tsx') what ? example(what, code, at) : bad(at, 'nobody checks this example')
    else if (lang === 'json') try { JSON.parse(code) } catch { bad(at, 'not JSON') }
  }
}
for (const f of globSync('guides/*/[0-9].tsx', { cwd: docs })) {
  const folder = join(out, f.replace(/^guides\/|\.tsx$/g, '').replace(/[\\/]/, '-')); mkdirSync(folder)
  for (const g of globSync('*.tsx', { cwd: dirname(join(docs, f)) }).filter((g) => !/^\d/.test(g))) writeFileSync(join(folder, g), readFileSync(join(docs, dirname(f), g)))
  writeFileSync(join(folder, 'app.tsx'), readFileSync(join(docs, f))); made.push({ folder, at: f })
}
const queue = [...made]
const cli = (folder) => new Promise((ok) => execFile(process.execPath, [join(kit, 'sideband.mjs'), 'check', folder], { env: { ...process.env, NO_COLOR: '1' } }, (e, o, r) => ok(e ? `${o}${r}`.trim() : '')))
await Promise.all(Array.from({ length: 6 }, async () => {
  for (let one; (one = queue.shift());) {
    const why = await cli(one.folder)
    if (why) { bad(one.at, why.replaceAll('\n', '\n    ')); continue }
    const room = await open(join(one.folder, 'app.tsx'))
    try { for (const who of ['you', 'mina']) for (const view of room.manifest.views) room[who].draw(view) } catch (e) { bad(one.at, `stops when drawn: ${e.message}`) } finally { room.close() }
  }
}))

// ---------- Links
const slug = (h) => h.toLowerCase().replace(/`/g, '').replace(/[^\p{L}\p{N}\s-]/gu, '').trim().replace(/\s/g, '-')
const heads = new Map(), headsOf = (f) => heads.get(f) ?? heads.set(f, new Set([...readFileSync(f, 'utf8').replace(/^```[\s\S]*?^```$/gm, '').matchAll(/^#+ (.+)$/gm)].map((m) => slug(m[1])))).get(f)
let links = 0
for (const page of pages) for (const m of readFileSync(join(docs, page), 'utf8').replace(/^ *```[\s\S]*?^ *```$/gm, '').matchAll(/\]\(([^)\s]+)\)/g)) {
  if (/^https?:/.test(m[1])) continue
  links++
  const [file, anchor] = m[1].split('#'), to = file ? resolve(docs, dirname(page), file) : join(docs, page)
  if (!existsSync(to)) bad(page, `${m[1]} leads nowhere`)
  else if (anchor && !headsOf(to).has(anchor)) bad(page, `${m[1]}: no such heading`)
}

// ---------- Is everything in the kit explained, and every quoted message real?
const all = pages.map((p) => readFileSync(join(docs, p), 'utf8')).join('\n')
const inner = ['Value', 'Shape', 'Of', 'When', 'Who', 'Rules', 'List', 'Thing', 'Keep', 'Drawn', 'Node', 'Point', 'Color', 'Line', 'View']
for (const n of names) if (!inner.includes(n) && !new RegExp(`\\b${n}\\b`).test(all)) bad('kit', `${n} isn't explained anywhere`)
const source = ['crates/ss-apps/src/rules.rs', 'crates/ss-apps/src/state.rs', 'crates/ss-apps/src/file.rs', 'experiments/sideband-apps/sdk/runtime.js', 'experiments/sideband-apps/sdk/bin/sideband.mjs', 'experiments/sideband-apps/sdk/play.js', 'apps/desktop/src-tauri/src/apps_starter.js', 'apps/desktop/src/features/apps/worker.ts'].map((f) => readFileSync(join(root, f), 'utf8')).join('\n').replaceAll("\\'", "'")
for (const m of readFileSync(join(docs, 'problems.md'), 'utf8').matchAll(/^\| ([^|]+) \| [^|]+ \|$/gm)) {
  if (['Message', '---'].includes(m[1])) continue
  // Names and numbers differ each time.
  const parts = m[1].split(/“[^”]*”|…|\{|\}|\(answer\)|\b3\b/).map((s) => s.trim().replace(/^[:.]\s*/, '')).filter((s) => s.length > 6)
  for (const p of parts) if (!source.includes(p)) bad('problems.md', `no such message: ${p}`)
}
console.log(problems.length ? problems.map((p) => `✗ ${p}`).join('\n') : `✓ ${pages.length} pages, ${made.length} examples built and drawn, ${links} links`)
process.exitCode = problems.length ? 1 : 0
