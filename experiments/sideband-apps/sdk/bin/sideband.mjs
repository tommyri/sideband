// The author's commands: new, dev, check, play, pack. PROOF OF CONCEPT.
import { spawn } from 'node:child_process'
import { createPrivateKey, createPublicKey, generateKeyPairSync, randomBytes, sign } from 'node:crypto'
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, realpathSync, renameSync, rmSync, statSync, watch, writeFileSync } from 'node:fs'
import { createInterface } from 'node:readline'
import { createRequire } from 'node:module'
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from 'node:path'
import { fileURLToPath } from 'node:url'

const sdk = dirname(dirname(fileURLToPath(import.meta.url)))
const home = process.env.SIDEBAND_POC_DIR, apps = process.env.SIDEBAND_POC_APPS_DIR
const require = createRequire(join(home, 'x.js'))
const esbuild = require('esbuild')
const color = process.stdout.isTTY ? (n, s) => `\x1b[${n}m${s}\x1b[0m` : (_, s) => s
const good = (s) => console.log(`${color(32, '✓')} ${s}`), bad = (s) => console.log(`${color(31, '✗')} ${s}`), soft = (s) => console.log(color(2, s))
const die = (s) => { bad(s); process.exit(1) }
// Older versions let code without rights still use the network.
if (Number(process.versions.node.split('.')[0]) < 25) die('This needs Node 25 or newer.')
const read = (p) => JSON.parse(readFileSync(p, 'utf8'))
/** How this was started, to show a command that works from here. */
const self = `node ${relative(process.cwd(), process.argv[1])}`
const slug = (s) => s.toLowerCase().normalize('NFKD').replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '')

/** An app by path, or by the name of its folder in my-apps or examples. */
function find(name = '.') {
  const at = [resolve(name), join(apps, name), join(sdk, '..', 'examples', name)].find((p) => existsSync(join(p, 'app.tsx')))
  return at ?? die(name === '.' ? 'There is no app.tsx here. Name an app, or make one with: new my-app' : `There is no app called “${name}”.`)
}

// ---------- Building
/** One key per author. An update must come from the same key. */
function author() {
  const file = join(home, 'author.json')
  if (!existsSync(file)) {
    mkdirSync(home, { recursive: true })
    writeFileSync(file, JSON.stringify({ secret: generateKeyPairSync('ed25519').privateKey.export({ type: 'pkcs8', format: 'pem' }) }), { mode: 0o600 })
  }
  const key = createPrivateKey(read(file).secret)
  return { key, open: createPublicKey(key).export({ format: 'jwk' }).x }
}
/** Nothing from this terminal goes along: it may hold keys and passwords. */
const bare = process.platform === 'win32' ? { SystemRoot: process.env.SystemRoot } : {}
function run(command, args, input) {
  return new Promise((ok) => {
    const child = spawn(command, args, { stdio: ['pipe', 'pipe', 'pipe'], timeout: 20000, windowsHide: true, env: bare })
    let out = '', err = ''
    child.stdout.on('data', (d) => { out += d }); child.stderr.on('data', (d) => { err += d })
    child.on('error', (e) => ok({ code: 1, out, err: String(e) })); child.on('close', (code) => ok({ code, out, err }))
    child.stdin.on('error', () => {}); child.stdin.end(input)
  })
}
const place = (l) => (l ? `${relative(process.cwd(), l.file) || l.file}:${l.line}:${l.column + 1}` : '')
const inside = (folder, file) => { const r = relative(folder, file); return r !== '..' && !r.startsWith(`..${sep}`) && !isAbsolute(r) }
/** These go along in the file, so a link must not bring something from elsewhere. */
const extras = (folder) => ['package.json', 'tsconfig.json', 'AGENTS.md', 'README.md'].filter((f) => existsSync(join(folder, f)))
const strayLink = (folder) => extras(folder).find((f) => !inside(realpathSync(folder), realpathSync(join(folder, f))))
async function build(folder) {
  let result
  const own = realpathSync(folder), kit = realpathSync(sdk), extra = extras(folder), linked = strayLink(folder)
  if (linked) return { error: `An app can only use files in its own folder, and ${linked} is a link to another place.` }
  try {
    result = await esbuild.build({
      absWorkingDir: folder, entryPoints: ['app.tsx'], bundle: true, write: false, format: 'iife', target: 'safari16', charset: 'utf8',
      jsx: 'automatic', jsxImportSource: 'sideband', alias: { sideband: join(sdk, 'runtime.js'), 'sideband/jsx-runtime': join(sdk, 'runtime.js') },
      sourcemap: 'external', outdir: 'out', sourcesContent: false, logLevel: 'silent', metafile: true,
    })
  } catch (e) { return { error: (e.errors ?? []).map((x) => `${place(x.location && { ...x.location, file: join(folder, x.location.file) })} ${x.text}`.trim()).join('\n') || String(e) } }
  // Its own files and the kit only. Otherwise it could import a file of yours,
  // which would then be inside the app you share. Links are followed first.
  const stray = Object.keys(result.metafile.inputs).map((f) => realpathSync(resolve(folder, f))).find((f) => !inside(own, f) && !inside(kit, f))
  if (stray) return { error: `An app can only use files in its own folder, not ${stray}` }
  const code = result.outputFiles.find((f) => f.path.endsWith('.js')).text, map = result.outputFiles.find((f) => f.path.endsWith('.map')).text
  // The app may be someone else's, so ask it what it is without any rights.
  const asked = await run(process.execPath, ['--permission', '--input-type=commonjs', '-'], `let d; globalThis.app = (x) => { d = x };\n${code}\n;process.stdout.write(JSON.stringify(d?.manifest ?? null))`)
  if (asked.code) return { error: asked.err.split('\n').find((l) => /Error/.test(l)) ?? 'The app stopped while starting.' }
  const manifest = JSON.parse(asked.out.split('\n').at(-1) || 'null')
  if (!manifest) return { error: 'app.tsx has to call app({ … }) once.' }
  const about = existsSync(join(folder, 'package.json')) ? read(join(folder, 'package.json')) : {}
  Object.assign(manifest, { project: about.sideband?.id ?? basename(folder), version: about.sideband?.version ?? 1, author: about.author ?? '' })
  const files = Object.keys(result.metafile.inputs).filter((f) => !f.startsWith('..') && !f.includes('node_modules'))
  const source = Object.fromEntries([...new Set([...files, ...extra])].filter((f) => existsSync(join(folder, f))).map((f) => [f, readFileSync(join(folder, f), 'utf8')]))
  const app = JSON.stringify({ manifest, code, source }), { key, open } = author()
  const file = JSON.stringify({ sideband: 1, app, key: Buffer.from(open, 'base64url').toString('base64'), signature: sign(null, Buffer.from(app), key).toString('base64') })
  // The same check the server makes.
  if (existsSync(process.env.SIDEBAND_POC_CHECK)) { const c = await run(process.env.SIDEBAND_POC_CHECK, [], file); if (c.code) return { error: c.err.trim() } }
  return { file, manifest, code, map, kb: Math.round(file.length / 1024) }
}
async function types(folder) {
  // Our own settings, not the folder's: those could make it write files anywhere.
  const at = join(home, 'types', `${slug(basename(folder))}-${process.pid}.json`), { compilerOptions } = read(join(sdk, 'template/tsconfig.json'))
  mkdirSync(dirname(at), { recursive: true })
  writeFileSync(at, JSON.stringify({ compilerOptions, include: ['ts', 'tsx'].map((x) => `${folder.replaceAll('\\', '/')}/**/*.${x}`), exclude: [`${folder.replaceAll('\\', '/')}/**/node_modules`] }))
  const { code, out } = await run(process.execPath, [require.resolve('typescript/lib/tsc.js'), '-p', at, '--noEmit', '--pretty', 'false'])
  rmSync(at, { force: true })
  return code ? out.trim().split('\n').filter((l) => /error TS/.test(l)).map((l) => l.replace(/^(.*?)\((\d+),(\d+)\): error TS\d+: /, (_, f, a, b) => `${relative(process.cwd(), resolve(f))}:${a}:${b} `)) : []
}

// ---------- Commands
const commands = {
  async new(name, ...more) {
    if (!name) die('Give it a name, such as: new my-app')
    const from = more.includes('--from') ? find(more[more.indexOf('--from') + 1]) : join(sdk, 'template')
    const folder = join(apps, slug(name) || die('That name has no letters in it.'))
    if (existsSync(folder)) die(`${relative(process.cwd(), folder)} is already there.`)
    cpSync(from, folder, { recursive: true, filter: (p) => !p.includes('node_modules') })
    if (!existsSync(join(folder, 'AGENTS.md'))) cpSync(join(sdk, 'template/AGENTS.md'), join(folder, 'AGENTS.md'))
    if (!existsSync(join(folder, 'tsconfig.json'))) cpSync(join(sdk, 'template/tsconfig.json'), join(folder, 'tsconfig.json'))
    writeFileSync(join(folder, 'package.json'), JSON.stringify({ name: slug(name), private: true, type: 'module', sideband: { id: randomBytes(8).toString('hex'), version: 1 } }, null, 2) + '\n')
    const main = join(folder, 'app.tsx'), title = name.charAt(0).toUpperCase() + name.slice(1).replaceAll('-', ' ')
    writeFileSync(main, readFileSync(main, 'utf8').replace(/^( {2}name: )'[^']*'/m, (_, a) => a + JSON.stringify(title).replace(/^"|"$/g, "'")))
    good(`Made ${relative(process.cwd(), folder) || folder}`)
    console.log(`
  See it in Sideband, and keep it up to date while you change app.tsx:
    ${self} dev ${slug(name)}

  Working with an AI agent? Point it at AGENTS.md in that folder.`)
  },
  async dev(name) {
    const folder = find(name), out = join(home, 'dev'), at = join(out, `${slug(basename(folder))}.json`)
    mkdirSync(out, { recursive: true })
    const put = (v) => { mkdirSync(out, { recursive: true }); writeFileSync(`${at}.part`, JSON.stringify({ name: basename(folder), folder, ...v })); renameSync(`${at}.part`, at) }
    let last = {}, turn = 0
    async function again() {
      const mine = ++turn, from = Date.now(), checking = types(folder), built = await build(folder)
      if (mine !== turn) return
      last = built.error ? { ...last, error: built.error, problems: [] } : { file: built.file, map: built.map, title: built.manifest.name, problems: [] }
      put(last)
      if (built.error) return bad(built.error)
      good(`${built.manifest.name} is in Sideband ${color(2, `(${Date.now() - from} ms)`)}`)
      const problems = await checking
      if (mine !== turn || !problems.length) return
      put((last = { ...last, problems }))
      problems.slice(0, 8).forEach(bad)
    }
    const stop = () => { rmSync(at, { force: true }); process.exit() }
    process.on('SIGINT', stop); process.on('SIGTERM', stop); process.on('SIGHUP', stop)
    await again()
    soft('  Look under “Making” in Sideband. Saving a file updates it there. Ctrl+C stops.')
    let wait
    watch(folder, { recursive: true }, (_, f) => { if (f && !/node_modules|\.sideband$|~$/.test(f)) { clearTimeout(wait); wait = setTimeout(again, 60) } })
    await new Promise(() => {})
  },
  async check(name) {
    const folder = find(name), [built, problems] = await Promise.all([build(folder), types(folder)])
    if (built.error) bad(built.error)
    problems.forEach(bad)
    if (built.error || problems.length) process.exit(1)
    good(`${built.manifest.name} is fine (${built.kb} KB)`)
  },
  async play(name) {
    const folder = realpathSync(find(name)), exe = process.env.SIDEBAND_POC_ROOM, script = join(folder, 'play.mjs')
    if (!existsSync(exe)) die('Build the test room first: cargo build -p ss-apps --bins')
    const built = await build(folder)
    if (built.error) die(built.error)
    const room = spawn(exe, [], { stdio: ['pipe', 'pipe', 'inherit'], windowsHide: true, env: bare }), answers = createInterface({ input: room.stdout })
    // Both the app and its script may be someone else's. They can read this app and nothing more.
    const engine = join(realpathSync(sdk), 'play.js')
    const child = spawn(process.execPath, ['--permission', `--allow-fs-read=${realpathSync(sdk)}${sep}*`, `--allow-fs-read=${folder}${sep}*`, engine, 'play'], { cwd: folder, stdio: ['ignore', 'inherit', 'inherit', 'ipc'], windowsHide: true, env: { ...bare, TZ: 'UTC' } })
    let ok = false
    const slow = setTimeout(() => { bad('It took more than a minute, so it was stopped.'); child.kill('SIGKILL') }, 60_000)
    answers.on('line', (l) => { if (child.connected) child.send({ answer: JSON.parse(l) }) })
    child.on('message', (m) => { if (m.ask) room.stdin.write(`${JSON.stringify(m.ask)}\n`); else ok = m.done === true })
    child.send({ job: { code: built.code, map: built.map, manifest: built.manifest, script: existsSync(script) ? script : null } })
    await new Promise((end) => { child.on('close', end); child.on('error', end) })
    clearTimeout(slow); room.stdin.end()
    if (!existsSync(script)) soft(`\n  Write ${relative(process.cwd(), script)} to press things as Alex, Mina, Owen and Jules. AGENTS.md shows how.`)
    if (!ok) process.exit(1)
  },
  async pack(name) {
    const folder = find(name), problems = await types(folder), about = join(folder, 'package.json')
    if (problems.length) { problems.forEach(bad); process.exit(1) }
    if (existsSync(join(folder, `${basename(folder)}.sideband`)) && existsSync(about) && !strayLink(folder)) {
      const p = read(about); if (p.sideband) { p.sideband.version = (p.sideband.version ?? 1) + 1; writeFileSync(about, JSON.stringify(p, null, 2) + '\n') }
    }
    const built = await build(folder)
    if (built.error) die(built.error)
    const at = join(folder, `${basename(folder)}.sideband`)
    rmSync(at, { force: true }) // A link there would send it somewhere else.
    writeFileSync(at, built.file)
    good(`${relative(process.cwd(), at)} · version ${built.manifest.version} · ${built.kb} KB`)
    soft('  Drop it in a channel. Anyone there can try it, and someone who manages the server can install it.')
  },
  help() {
    const names = (d) => (existsSync(d) ? readdirSync(d).filter((f) => statSync(join(d, f)).isDirectory()).join(', ') : '')
    console.log(`sideband new <name>              make an app
sideband new <name> --from <app> start from an example
sideband dev <name>              show an app in Sideband while you change it
sideband check <name>            look for mistakes
sideband play <name>             use it as four people, without a window
sideband pack <name>             make one file to share

Your apps: ${names(apps) || 'none yet'}
Examples:  ${names(join(sdk, '..', 'examples'))}`)
  },
}
const [command = 'help', ...rest] = process.argv.slice(2)
await (Object.hasOwn(commands, command) ? commands[command] : commands.help)(...rest)
