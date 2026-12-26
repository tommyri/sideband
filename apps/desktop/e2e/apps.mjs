// Runs apps, hostile ones too, in the real worker (#239). The page comes from
// the dev server, so this also shows that development has the protection.
import assert from 'node:assert/strict'
import { once } from 'node:events'
import { readFileSync } from 'node:fs'
import { createServer as listen } from 'node:http'
import { after, before, test } from 'node:test'
import { chromium } from 'playwright'
import { createServer, preview } from 'vite'

const POLICY = readFileSync(new URL('../app-worker-policy.txt', import.meta.url), 'utf8').trim()
const WORKER = readFileSync(new URL('../public/app-worker.js', import.meta.url), 'utf8')
let browser, server, outside, port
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
  // Chromium keeps pages that a test makes up away from this computer. That
  // would hide what gets out.
  browser = await chromium.launch({ args: ['--disable-features=LocalNetworkAccessChecks'] })
})
after(async () => {
  await browser?.close()
  await server?.close()
  outside?.close()
})

/** An empty page with Sideband's address and the runner. */
async function open(t, worker) {
  const page = await browser.newPage()
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  const url = `http://127.0.0.1:${server.httpServer.address().port}`
  await page.route(url + '/empty', (route) =>
    route.fulfill({ contentType: 'text/html', body: '<!doctype html><title>Apps</title>' }),
  )
  if (worker) await page.route(url + '/app-worker.js', (route) => route.fulfill(worker))
  await page.goto(url + '/empty')
  await page.evaluate(async () => {
    // Native code keeps the time and measures. Two apps may work at once.
    globalThis.memory = 0
    globalThis.__TAURI_INTERNALS__ = {
      invoke: async (_, { wait }) => {
        await new Promise((resolve) => setTimeout(resolve, wait))
        return { working: 2, memory: [memory] }
      },
    }
    const { startApp } = await import('/src/features/apps/runner.ts')
    globalThis.start = async (code) => {
      const app = startApp(code)
      await app.ready
      return app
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
  return page
}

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
        const { action, value } = views[0][1]
        return { views, changes: await app.act(action, { votes: 2 }, value) }
      },
    ),
  )
  const vote = { kind: 'action', label: 'Vote', action: 'vote', value: { more: 1 } }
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
      'view[0] must be one text, button, row or column.',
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
      return Array.from({ length: 9999 }, () => 1)`,
      'That has too many parts.',
    ],
  ])
    assert.equal(await page.evaluate((code) => show(code), code), 'Error: ' + why, code)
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
  const left = await page.evaluate(
    ([port, ways]) =>
      show(`const port = ${port}, tag = 'app'; ${ways}
        const open = []
        for (const name in ways) try { ways[name](); open.push(name) } catch {}
        return [{ text: open.join() || 'nothing' }]`),
    // import() is part of the language, so it can't be removed. It is refused.
    [port, WAYS.replaceAll('import(', 'gone(')],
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
    await page.evaluate(() => show('return []')),
    'Error: Apps can’t run here: the protection around them is missing.',
  )
})

test('no app code can wake up later', async (t) => {
  const page = await open(t)
  const view = (code) => page.evaluate((code) => show(code), code)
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

test('a stuck app is stopped, and nothing takes its place before it is gone', async (t) => {
  const page = await open(t)
  const seen = await page.evaluate(async () => {
    const stuck = [
      'app({ view() { for (;;); } })',
      // It answers first, and only then never stops.
      'app({ view() { const go = () => Promise.resolve().then(go); go(); return [] } })',
    ]
    const from = performance.now()
    const since = () => performance.now() - from
    const stopped = stuck.map(async (code) => [await tell(code, (app) => app.view(null)), since()])
    // Both places are taken, so this one waits.
    while ((await navigator.locks.query()).held.length < 2) await new Promise((r) => setTimeout(r))
    const other = [await show('return [{ text: "Fine" }]'), since()]
    return { stopped: await Promise.all(stopped), other }
  })
  for (const [why, after] of seen.stopped) {
    assert.equal(why, 'Error: The app took too long.')
    assert(after > 900 && after < 2500, `stopped after ${after} ms`)
  }
  assert.deepEqual(seen.other[0], [{ kind: 'text', text: 'Fine', style: 'body' }])
  // Chromium lets stuck code run for 2 more seconds.
  assert(seen.other[1] > 2800, `waited ${seen.other[1]} ms`)
})

test('too much memory stops the app that is busy, and the rest start afresh', async (t) => {
  const page = await open(t)
  const seen = await page.evaluate(async () => {
    const count = 'let drawn = 0; app({ view: () => [{ text: `${++drawn}` }] })'
    const app = await start(count)
    const views = [await app.view(null), await app.view(null)]
    const hog = tell('app({ view() { for (;;); } })', (app) => app.view(null))
    await new Promise((resolve) => setTimeout(resolve, 400))
    memory = 600 * 1024 * 1024
    const why = await hog
    views.push(await app.view(null))
    app.stop()
    return { why, views: views.map(([{ text }]) => text) }
  })
  assert.deepEqual(seen, {
    why: 'Error: The app used too much memory.',
    views: ['1', '2', '1'],
  })
})

test('the built files have the policy too', async () => {
  const built = await preview({ preview: { host: '127.0.0.1', port: 0, open: false } })
  try {
    const url = `http://127.0.0.1:${built.httpServer.address().port}/app-worker`
    const worker = await fetch(url + '.js')
    assert.equal(worker.headers.get('content-security-policy'), POLICY)
    assert.equal(await worker.text(), WORKER)
    // Missing, it would look as if the policy had blocked it.
    assert.match(await (await fetch(url + '-check.js')).text(), /^\/\/ app-worker\.js tries/)
  } finally {
    await built.close()
  }
})
