// Opens an app as four people for our own checks. The engine is the one that
// `sideband play` uses, but here it runs in this process.
import { spawn } from 'node:child_process'
import { createRequire } from 'node:module'
import { dirname, join } from 'node:path'
import { createInterface } from 'node:readline'
import { fileURLToPath } from 'node:url'
import { room } from '../../sdk/play.js'

process.env.TZ = 'UTC' // As the room's own clock.
const here = dirname(fileURLToPath(import.meta.url)), kit = join(here, '../..'), sdk = join(kit, 'sdk')
const esbuild = createRequire(join(kit, 'x.js'))('esbuild')
const exe = join(kit, '../../target/debug', process.platform === 'win32' ? 'ss-apps-room.exe' : 'ss-apps-room')
const words = (n) => (Array.isArray(n) ? n.map(words).join('') : n && typeof n === 'object' ? words(n.children) : n === null || n === undefined || typeof n === 'boolean' ? '' : String(n))
const all = (n, f, out = []) => { if (Array.isArray(n)) n.forEach((c) => all(c, f, out)); else if (n && typeof n === 'object') { if (n.el && f(n)) out.push(n); Object.values(n).forEach((c) => all(c, f, out)) } return out }

export async function open(file) {
  const built = await esbuild.build({ entryPoints: [file], bundle: true, write: false, format: 'iife', jsx: 'automatic', jsxImportSource: 'sideband', alias: { sideband: join(sdk, 'runtime.js'), 'sideband/jsx-runtime': join(sdk, 'runtime.js') }, logLevel: 'silent' })
  const child = spawn(exe), lines = createInterface({ input: child.stdout })[Symbol.asyncIterator]()
  child.stderr.pipe(process.stderr)
  const ask = async (q) => { child.stdin.write(`${JSON.stringify(q)}\n`); return JSON.parse((await lines.next()).value) }
  const close = () => child.stdin.end()
  try {
    const r = await room({ code: built.outputFiles[0].text, ask })
    for (const id of ['you', 'mina', 'owen', 'jules']) {
      const p = r[id]
      Object.assign(p, { look: p.gets, data: () => p.gets().data, draw: p.tree, force: (...changes) => p.raw(changes), parts: (el, view) => all(p.tree(view), (n) => n.el === el),
        text: (view) => words(all(p.tree(view), (n) => ['Text', 'Label', 'Button'].includes(n.el)).map((n) => `${words(n)}\n`)) })
    }
    return { ...r, close }
  } catch (e) { close(); throw e }
}
