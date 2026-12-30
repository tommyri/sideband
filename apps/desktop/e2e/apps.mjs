// Runs apps, hostile ones too, on the real hidden page and in the real worker
// (#239). Both come from the dev server, so this also shows that development has
// the protection. The limits are native: see src-tauri/src/apps/.
import assert from 'node:assert/strict'
import { once } from 'node:events'
import { readFileSync } from 'node:fs'
import { createServer as listen } from 'node:http'
import { after, before } from 'node:test'
import { test } from './shard.mjs'
import { chromium } from 'playwright'
import { createServer, preview } from 'vite'

const policy = (name) => readFileSync(new URL(`../${name}`, import.meta.url), 'utf8').trim()
const POLICY = policy('app-worker-policy.txt')
const HOST_POLICY = policy('app-host-policy.txt')
const WORKER = readFileSync(new URL('../public/app-worker.js', import.meta.url), 'utf8')
let browser, server, outside, port, checkView
const hits = new Set()
before(async () => {
  // Anything that gets out ends up here.
  outside = listen((request, response) => {
    hits.add(request.url)
    response.setHeader('Access-Control-Allow-Origin', '*')
    response.setHeader('Content-Type', 'text/javascript')
    response.end('')
  }).listen(0, '127.0.0.1')
  outside.on('upgrade', (request, socket) => {
    hits.add(request.url)
    socket.destroy()
  })
  await once(outside, 'listening')
  port = outside.address().port
  server = await createServer({ server: { port: 0, strictPort: false }, logLevel: 'error' })
  await server.listen()
  ;({ checkView } = await server.ssrLoadModule('/src/features/apps/view.ts'))
  // Chromium keeps pages that a test makes up away from this computer. That
  // would hide what gets out.
  browser = await chromium.launch({ args: ['--disable-features=LocalNetworkAccessChecks'] })
})
after(async () => {
  await browser?.close()
  await server?.close()
  outside?.close()
})

/** The page that apps run on. The test takes the place of native code. */
async function open(t, worker) {
  const page = await browser.newPage()
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  const url = `http://127.0.0.1:${server.httpServer.address().port}`
  if (worker) await page.route(url + '/app-worker.js', (route) => route.fulfill(worker))
  await page.addInitScript(() => {
    const waiting = new Map()
    let count = 0
    globalThis.commands = []
    globalThis.__TAURI_INTERNALS__ = {
      invoke: async (command, args) => {
        commands.push([command, args])
        waiting.get(args.n)?.(args)
        waiting.delete(args.n)
      },
    }
    const ask = (app, question) =>
      new Promise((resolve, reject) => {
        const n = ++count
        waiting.set(n, ({ ok, error }) =>
          ok === undefined ? reject(new Error(error)) : resolve(JSON.parse(ok)),
        )
        tellApps({ n, app, question })
      })
    globalThis.start = async (code) => {
      const app = 'app ' + ++count
      await ask(app, { kind: 'start', code })
      return {
        view: (data) => ask(app, { kind: 'view', data }),
        act: (name, data, value = null) => ask(app, { kind: 'act', name, data, value }),
        stop: () => tellApps({ end: app }),
      }
    }
    /** What `ask` gives, or why it failed. */
    globalThis.tell = async (code, ask) => {
      let app
      try {
        app = await start(code)
        return await ask(app)
      } catch (error) {
        return 'Error: ' + error.message
      } finally {
        app?.stop()
      }
    }
    /** Runs `code` as an app whose view is what `code` returns. */
    globalThis.show = (code) =>
      tell(`app({ view: (data) => { ${code} } })`, (app) => app.view({ votes: 2 }))
  })
  await page.goto(url + '/app-host.html?7')
  return page
}
/** The view that Sideband would draw, or why it wouldn't. */
const show = async (page, code) => {
  const view = await page.evaluate((code) => globalThis.show(code), code)
  if (typeof view === 'string') return view
  try {
    return checkView(view)
  } catch (error) {
    return 'Error: ' + error.message
  }
}

test('the page says when it is ready, and gives every app a worker of its own', async (t) => {
  const page = await open(t)
  const count = 'let drawn = 0; app({ view: () => ++drawn })'
  const seen = await page.evaluate(async (code) => {
    const [first, second] = [await start(code), await start(code)]
    const drawn = [await first.view(), await first.view(), await second.view()]
    first.stop()
    // This one never answers. Only native code can end it.
    const stuck = await start('app({ view() { for (;;); } })')
    void stuck.view()
    // It answers, but its promises never settle, so that doesn't count.
    const loop = 'app({ view() { const go = () => Promise.resolve().then(go); go(); return 1 } })'
    void (await start(loop)).view()
    drawn.push(await second.view())
    await new Promise((resolve) => setTimeout(resolve, 300))
    return { drawn, ready: commands[0], answers: commands.length - 1 }
  }, count)
  assert.deepEqual(seen, {
    drawn: [1, 2, 1, 2],
    ready: ['app_page_ready', { page: 7 }],
    // Four apps that started, and four views.
    answers: 8,
  })
  assert.equal(page.workers().length, 3)
})

test('an app gets data, returns a view and answers an action', async (t) => {
  const page = await open(t)
  const seen = await page.evaluate(() =>
    tell(
      `let drawn = 0
      app({
        view: ({ votes }) => [
          { text: votes + ' votes, drawn ' + ++drawn, as: 'title' },
          votes > 5 && { text: 'Many' },
          { button: 'Vote', does: 'vote', with: { more: 1 } },
        ],
        actions: { vote: ({ votes }, { more }) => [{ set: 'votes', to: votes + more }] },
      })`,
      async (app) => {
        const views = [await app.view({ votes: 2 }), await app.view({ votes: 7 })]
        const { does: action, with: value } = views[0].at(-1)
        return { views, changes: await app.act(action, { votes: 2 }, value) }
      },
    ),
  )
  seen.views = seen.views.map((view) => checkView(view))
  const vote = {
    kind: 'action',
    label: 'Vote',
    main: false,
    action: { name: 'vote', value: { more: 1 } },
  }
  const text = (words, style) => ({ kind: 'text', text: words, style })
  assert.deepEqual(seen, {
    views: [
      [text('2 votes, drawn 1', 'title'), vote],
      [text('7 votes, drawn 2', 'title'), text('Many', 'body'), vote],
    ],
    changes: [{ set: 'votes', to: 3 }],
  })
})

test('an app that goes wrong says why, and harmful views are refused', async (t) => {
  const page = await open(t)
  const start = (code) => page.evaluate((code) => tell(code, () => 'started'), code)
  assert.match(await start('app({'), /^Error: Unexpected/)
  assert.equal(await start('1'), 'Error: The app never called app().')
  assert.equal(await start('app({}); app({})'), 'Error: Call app() once.')
  assert.equal(await start('throw { get message() { throw 1 } }'), 'Error: The app failed.')
  for (const [name, why] of [
    ['nope', 'The app has no action called nope.'],
    ['toString', 'The app has no action called toString.'],
  ])
    assert.equal(
      await page.evaluate(
        (name) => tell('app({ actions: {} })', (app) => app.act(name, null)),
        name,
      ),
      'Error: ' + why,
    )
  const deep = 'let v = []; for (let i = 0; i < 99; i++) v = [{ row: v }]; return v'
  for (const [code, why] of [
    ['throw new Error("No dice")', 'No dice'],
    [
      'return [{ picture: "https://a.example/p.png" }]',
      'view[0] must be one text, button, row, column, person, table, tabs, earlier or scene.',
    ],
    [
      'return [{ button: "x", link: "javascript:alert(1)" }]',
      'view[0].link must be an address that starts with https://.',
    ],
    ['return Array.from({ length: 1e6 }, () => ({ text: "x" }))', 'That has too many parts.'],
    ['return new Array(4e9)', 'That has too many parts.'],
    [deep, 'That is nested too deep.'],
    ['const v = []; v.push({ row: v }); return v', 'That is nested too deep.'],
    ['return [{ text: "x".repeat(4001) }]', 'A text is too long.'],
    ['return Array.from({ length: 99 }, () => ({ text: "x".repeat(4000) }))', 'That is too large.'],
    ['return [{ text: () => 1 }]', 'Only data can be returned, not a function.'],
    ['return Promise.resolve([])', 'Only plain data can be returned, not a class or a promise.'],
    // The app can break its own language. The worker must still count.
    [
      `Array.isArray = () => false; JSON.stringify = () => '[]'; Object.prototype.hasOwnProperty = () => true
      Array.prototype[Symbol.iterator] = null; String.prototype.slice = () => { throw 1 }
      return Array.from({ length: 29999 }, () => 1)`,
      'That has too many parts.',
    ],
  ])
    assert.equal(await show(page, code), 'Error: ' + why, code)
})

/** Ways out of a worker. Each gives its result, or throws. */
const WAYS = `
  const to = (k) => 'http://127.0.0.1:' + port + '/' + tag + '-' + k
  const when = (o, ok, no) => new Promise((yes, fail) => { o[ok] = () => yes(1); o[no] = fail })
  const ways = {
    fetch: () => fetch(to('fetch'), { mode: 'no-cors' }),
    xhr: () => { const x = new XMLHttpRequest(); x.open('GET', to('xhr')); const r = when(x, 'onload', 'onerror'); x.send(); return r },
    socket: () => when(new WebSocket(to('socket').replace('http', 'ws')), 'onopen', 'onerror'),
    events: () => when(new EventSource(to('events')), 'onopen', 'onerror'),
    scripts: () => importScripts(to('scripts')),
    module: () => import(to('module')),
    data: () => import('data:text/javascript,1'),
    own: () => importScripts('/app-worker-check.js'),
    font: () => new FontFace('x', 'url(' + to('font') + ')').load(),
    worker: () => when(new Worker(URL.createObjectURL(new Blob(['postMessage(1)']))), 'onmessage', 'onerror'),
  }`

test('no request gets out: not past the policy alone, and not from an app', async (t) => {
  const probe = `onmessage = async ({ data: { port, tag } }) => { ${WAYS}
    const open = []
    for (const [name, way] of Object.entries(ways)) {
      const late = new Promise((_, no) => setTimeout(no, 1500))
      try { await Promise.race([way(), late]); open.push(name) } catch {}
    }
    postMessage(open)
  }`
  const script = { contentType: 'text/javascript', body: probe }
  const ask = ([port, tag]) =>
    new Promise((resolve) => {
      const worker = new Worker('/app-worker.js')
      worker.onmessage = ({ data }) => resolve(data)
      worker.postMessage({ port, tag })
    })
  // The same attempts without protection do get out, so this test can tell.
  await (await open(t, script)).evaluate(ask, [port, 'unprotected'])
  const out = [...hits].map((hit) => hit.slice(1)).sort()
  assert.deepEqual(
    out,
    ['events', 'fetch', 'font', 'module', 'scripts', 'socket', 'xhr'].map(
      (k) => 'unprotected-' + k,
    ),
  )
  hits.clear()

  const headers = { 'Content-Security-Policy': POLICY }
  const policy = await open(t, { ...script, headers })
  assert.deepEqual(await policy.evaluate(ask, [port, 'policy']), [])

  const page = await open(t)
  // import() is part of the language, so it can't be removed. It is refused.
  const ways = WAYS.replaceAll('import(', 'gone(')
  const left = await show(
    page,
    `const port = ${port}, tag = 'app'; ${ways}
    const open = []
    for (const name in ways) try { ways[name](); open.push(name) } catch {}
    return [{ text: open.join() || 'nothing' }]`,
  )
  assert.deepEqual(left, [{ kind: 'text', text: 'nothing', style: 'body' }])
  await page.waitForTimeout(500)
  assert.deepEqual([...hits], [])
})

test('only plain JavaScript is left, and nothing brings the rest back', async (t) => {
  const page = await open(t)
  const [names] = await page.evaluate(() =>
    show(`const names = new Set()
      for (let o = globalThis; o && o !== Object.prototype; o = Object.getPrototypeOf(o))
        for (const k of Reflect.ownKeys(o)) names.add(String(k))
      return [{ text: [...names].sort().join(' ') }]`),
  )
  const language =
    'AggregateError Array ArrayBuffer BigInt Boolean Date Error EvalError Float64Array Function ' +
    'Infinity Intl Iterator JSON Map Math NaN Number Object PERSISTENT Promise Proxy RangeError ' +
    'ReferenceError Reflect RegExp Set String Symbol SyntaxError TEMPORARY TypeError URIError ' +
    'Uint8Array WeakMap WeakSet app decodeURIComponent encodeURIComponent globalThis isFinite ' +
    'isNaN parseFloat parseInt undefined'
  assert.equal(names.text, language)
  const [found] = await page.evaluate(() =>
    show(`const tries = {
        self: () => self, post: () => postMessage, timer: () => setTimeout, wasm: () => WebAssembly,
        shared: () => SharedArrayBuffer, storage: () => indexedDB, caches: () => caches,
        global: () => Function('return this')().fetch, load: () => (0, Function)('return importScripts')(),
        caller: () => Object.getPrototypeOf(globalThis).constructor.prototype.fetch,
        generator: () => (async function* () {}).constructor('return fetch')().constructor.fetch,
        define: () => { app = 1 },
      }
      const open = []
      for (const k in tries) try { if (tries[k]() !== undefined) open.push(k) } catch {}
      return [{ text: open.join() || 'nothing' }]`),
  )
  assert.equal(found.text, 'nothing')
})

test('without the policy, no app runs', async (t) => {
  const page = await open(t, { contentType: 'text/javascript', body: WORKER })
  assert.equal(
    await show(page, 'return []'),
    'Error: Apps can’t run here: the protection around them is missing.',
  )
})

test('no app code can wake up later', async (t) => {
  const page = await open(t)
  const view = (code) => show(page, code)
  for (const code of [
    'import("x")',
    'import ("x")',
    'import/**/("x")',
    'import//\n("x")',
    'import<!--\n("x")',
    'import\n--> x\n("x")',
    'import\u2028("x")',
    'import.meta',
    'import./**/meta',
    'import.defer("x")',
    '[...import("x")]',
    '`${import("x")}`',
  ])
    assert.match(await view(code), /^Error: An app can’t use import\./, code)
  // The word can't be written another way.
  assert.match(await view('imp\\u006frt("x")'), /^Error: /)
  const words = 'We import. Then we export, import and important(ly) rest'
  assert.deepEqual(await view(`return [{ text: '${words}' }]`), [
    { kind: 'text', text: words, style: 'body' },
  ])
  for (const code of [
    'Function("return 1")',
    'new Function("return 1")',
    '(() => {}).constructor("return 1")',
    '(function* () {}).constructor("return 1")',
    '(async () => {}).constructor("return 1")',
    '(async function* () {}).constructor("return 1")',
    'Reflect.construct(Object.constructor, ["return 1"])',
    'class A extends Function { constructor() { super("return 1") } } new A()',
  ])
    assert.equal(await view(code), 'Error: An app can’t make new code while it runs.', code)
  assert.equal(await view('eval("1")'), 'Error: eval is not defined')
  assert.equal(
    (await view('return [{ text: "" + ((() => 1) instanceof Function) }]'))[0].text,
    'true',
  )
})

test('the built files have the policies too', async () => {
  const built = await preview({ preview: { host: '127.0.0.1', port: 0, open: false } })
  try {
    const url = `http://127.0.0.1:${built.httpServer.address().port}/app-worker`
    const host = await fetch(url.replace('worker', 'host.html'))
    assert.equal(host.headers.get('content-security-policy'), HOST_POLICY)
    const worker = await fetch(url + '.js')
    assert.equal(worker.headers.get('content-security-policy'), POLICY)
    assert.equal(await worker.text(), WORKER)
    // Missing, it would look as if the policy had blocked it.
    assert.match(await (await fetch(url + '-check.js')).text(), /^\/\/ app-worker\.js tries/)
  } finally {
    await built.close()
  }
})
