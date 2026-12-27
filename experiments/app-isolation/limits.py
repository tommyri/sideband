#!/usr/bin/env python3
"""Prepares a test build that measures the limits in Sideband itself.

usage: limits.py          from the repository root, with a clean checkout

It applies test.patch, points it at the real runner on its hidden page, and
adds the phases `limits`, `escape`, `stuck`, `rest`, `close` and `limitvoice`. The README has the
commands to build it, run it and undo it.
"""
import json, os, subprocess
U = dict(encoding='utf-8', newline='')
subprocess.run(['git', 'apply', '--exclude=apps/desktop/src-tauri/src/lib.rs', '--exclude=Cargo.lock', 'experiments/app-isolation/test.patch'], check=True)
def edit(path, *pairs):
    s = open(path, **U).read(); crlf = '\r\n' in s; s = s.replace('\r\n', '\n')
    for a, b in pairs:
        assert s.count(a) == 1, (path, s.count(a), a); s = s.replace(a, b)
    open(path, 'w', **U).write(s.replace('\n', '\r\n') if crlf else s)
D = 'apps/desktop/'
edit(D + 'src-tauri/src/lib.rs',
  ('mod server_settings;\n', 'mod server_settings;\nmod spike;\n'),
  ('    network_threads::install().expect("failed to start the network threads");\n', '    if spike::peer() { return; }\n    if !spike::boost() { network_threads::install().expect("failed to start the network threads"); }\n'),
  ('        apps::start_app,\n', '        apps::start_app,\n        spike::spike_watch, spike::spike_close, spike::spike_busy, spike::spike_mic, spike::spike_hide, spike::spike_voice, spike::spike_pause, spike::spike_net, spike::spike_mix, spike::spike_hog, spike::spike_short, spike::spike_log, spike::spike_port, spike::spike_next, spike::spike_quit, spike::spike_stats, spike::spike_ticks, spike::spike_footprint,\n'),
  ('    tray.build(app)?;\n    Ok(())\n', '    tray.build(app)?;\n    spike::open(app)?;\n    Ok(())\n'))
p = D + 'src-tauri/src/spike.rs'; s = open(p, **U).read().replace('\r\n', '\n')
i = s.index('    let config = app.config().app.windows[0].clone();'); j = s.index('    find_pid(&window);\n    Ok(())')
s = s[:i] + '    use tauri::Manager;\n    let window = app.get_webview_window("main").unwrap();\n' + s[j:] + '''
static BUSY: Mutex<Vec<std::process::Child>> = Mutex::new(Vec::new());
/// Twice as many other busy programs as there are cores.
#[tauri::command]
pub fn spike_busy(on: bool) {
    let mut all = BUSY.lock().unwrap();
    if on { for _ in 0..2 * std::thread::available_parallelism().unwrap().get() { let mut command = std::process::Command::new(if cfg!(windows) { "python" } else { "python3" }); command.args(["-c", "while True: pass"]);
        #[cfg(windows)] { use std::os::windows::process::CommandExt; command.creation_flags(0x0800_0000); }
        all.push(command.spawn().unwrap()); } }
    else { for mut child in all.drain(..) { let _ = child.kill(); let _ = child.wait(); } }
}
#[tauri::command]
pub fn spike_hide(window: tauri::WebviewWindow, hide: bool) { if hide { window.hide().unwrap() } else { window.show().unwrap() } }
'''
s += '''
struct Watched { process: crate::apps::Process, id: u32, opened: u32, top: Vec<u64>, empty: Vec<u64>, ended: Option<std::time::Instant> }
static WATCHED: Mutex<Option<Watched>> = Mutex::new(None);
/// Called for every new hidden page. Looks at its process every 5 ms.
pub fn opened(id: u32) {
    let mut all = WATCHED.lock().unwrap(); let count = all.as_ref().map_or(0, |w| w.opened);
    if all.is_none() { std::thread::spawn(|| loop { std::thread::sleep(std::time::Duration::from_millis(5)); let mut all = WATCHED.lock().unwrap(); let w = all.as_mut().unwrap();
        match w.process.memory() { Some(m) => for (t, m) in w.top.iter_mut().zip(m) { *t = (*t).max(m) }, None => { w.ended.get_or_insert_with(std::time::Instant::now); } } }); }
    let process = crate::apps::Process::new(id.try_into().unwrap()).unwrap(); let empty = process.memory().unwrap();
    let top = all.as_ref().map_or(empty.clone(), |w| w.top.clone());
    *all = Some(Watched { process, id, opened: count + 1, top, empty, ended: all.as_ref().and_then(|w| w.ended) });
}
/// Waits, then tells about the hidden page: MB in use, MB at most since the last reset, and how long ago one ended.
#[tauri::command]
pub async fn spike_watch(wait: u32, reset: bool) -> serde_json::Value {
    tokio::time::sleep(std::time::Duration::from_millis(wait.into())).await;
    let mut all = WATCHED.lock().unwrap(); let Some(w) = all.as_mut() else { return serde_json::json!({ "opened": 0 }) };
    let mb = |m: &[u64]| m.iter().map(|b| b >> 20).collect::<Vec<_>>(); let now = w.process.memory();
    let seen = serde_json::json!({ "opened": w.opened, "process": w.id, "now": now.as_deref().map(mb), "empty": mb(&w.empty), "top": mb(&w.top), "endedAgo": w.ended.map(|t| t.elapsed().as_secs_f64() * 1000.0) });
    if reset { w.ended = None; w.top = now.unwrap_or(vec![0; 2]); } seen
}
#[tauri::command]
pub fn spike_close(window: tauri::WebviewWindow) { use tauri::Manager; window.state::<crate::state::AppState>().close_to_tray.store(false, std::sync::atomic::Ordering::Relaxed); window.close().unwrap() }
'''
# An open microphone, for `voice.py ... mic=plain` or `mic=cleaned`.
for a, b in [
  ('start_muted: source != AudioSource::Test,', 'start_muted: source != AudioSource::Test && env("SPIKE_MIC").is_empty(), processing: cleaning(),'),
  ('"sent": stats.sent_packets,', '"sent": stats.sent_packets, "overruns": stats.overruns, "overBudget": stats.processing_over_budget, "mic": env("SPIKE_MIC"),'),
]:
    assert s.count(a) == 1, a; s = s.replace(a, b)
s += '''
fn cleaning() -> ss_audio::processing::ProcessingConfig {
    use ss_audio::processing::{NoiseSuppression, ProcessingConfig};
    if env("SPIKE_MIC") == "cleaned" { ProcessingConfig { echo_cancellation: true, noise_suppression: NoiseSuppression::RnNoise, gain_control: true } } else { ProcessingConfig::OFF }
}
/// When each 10 ms from the microphone arrived since the last question. Keeps no sound.
#[tauri::command]
pub fn spike_mic() -> serde_json::Value {
    static SINCE: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    let now = std::time::Instant::now(); let since = SINCE.lock().unwrap().replace(now).unwrap_or(now);
    let mut at = std::mem::take(&mut *ss_client_core::voice::SPIKE_CAPTURE.lock()); at.insert(0, since); at.push(now.max(since));
    let gaps: Vec<f64> = at.windows(2).map(|w| w[1].saturating_duration_since(w[0]).as_secs_f64() * 1000.0).collect();
    serde_json::json!({ "gotMs": (at.len() - 2) * 10, "ofMs": now.duration_since(since).as_secs_f64() * 1000.0, "max": gaps.iter().copied().fold(0.0, f64::max), "over40": gaps.iter().filter(|g| **g > 40.0).count() })
}
'''
open(p, 'w', **U).write(s)
V = 'crates/ss-client-core/src/voice/'
edit(V + 'mod.rs', ('pub static SPIKE_LATE:', 'pub static SPIKE_CAPTURE: parking_lot::Mutex<Vec<std::time::Instant>> = parking_lot::Mutex::new(Vec::new());\n/// Test only.\npub static SPIKE_LATE:'))
edit(V + 'worker.rs', ('                self.capture_once(now);\n', '                if self.config.source == AudioSource::Device { super::SPIKE_CAPTURE.lock().push(now); }\n                self.capture_once(now);\n'))
edit(D + 'src-tauri/src/apps/mod.rs', ('mod process;\n', 'pub(crate) mod process;\npub use process::Process;\n'))
edit(D + 'src-tauri/src/apps/page.rs', ('            if self.process.is_some() {\n', '            if let Some(process) = &self.process {\n                crate::spike::opened(process.number());\n'))
q = D + 'src-tauri/src/apps/process.rs'; t = open(q, **U).read().replace('\r\n', '\n').replace('pub(super) fn new(', 'pub fn new(')
t = t.replace('        pub fn end(&self) {\n            if self.usage()', '        pub fn number(&self) -> u32 { self.id.cast_unsigned() }\n        pub fn end(&self) {\n            if self.usage()')
t = t.replace('        pub fn end(&self) {\n            // SAFETY: the handle', '        pub fn number(&self) -> u32 { unsafe { windows::Win32::System::Threading::GetProcessId(self.handle()) } }\n        pub fn end(&self) {\n            // SAFETY: the handle')
t = t.replace('        #[allow(unsafe_code, reason = "the system call has', '        pub fn number(&self) -> u32 { self.id }\n        #[allow(unsafe_code, reason = "the system call has')
assert t.count('fn number') == 3; open(q, 'w', **U).write(t)
# Without the starter script's clean-up, only the policy is left. The test's own way in runs
# every attempt there, on the real hidden page, with what the clean-up takes away later.
KEPT = 'fetch XMLHttpRequest WebSocket EventSource importScripts FontFace WebTransport Worker Blob URL WebAssembly indexedDB caches BroadcastChannel setTimeout'.split()
probe = open(D + 'public/spike-open/probe.js', **U).read().replace('\r\n', '\n')
for a, b in [('onmessage = async ({ data: { port, tag } }) => {', 'return async ({ port, tag }) => {'), ('  postMessage(out)\n', '  return out\n')]:
    assert probe.count(a) == 1, a; probe = probe.replace(a, b)
edit(D + 'public/app-worker.js', ("'use strict'\n", "'use strict'\n;(() => {\nconst attempt = ((" + ', '.join(KEPT) + ') => {\n' + probe + '})(' + ', '.join(f"typeof self.{k} === 'function' && !self.{k}.prototype ? self.{k}.bind(self) : self.{k}" for k in KEPT) + ''')
const post = self.postMessage.bind(self); let mine = false, found = 'still trying'
self.addEventListener('message', (event) => { const { n, question } = event.data
  if (question.kind === 'start' && question.code.startsWith('PROBE')) { mine = true; attempt(JSON.parse(question.code.slice(5))).then((out) => { found = out }, (e) => { found = String(e) }) }
  if (mine) { event.stopImmediatePropagation(); post({ n, ok: JSON.stringify([{ text: JSON.stringify(found) }]) }) } })
})()
'''))
PHASES = r'''
  // Every way out, against each layer. Whatever gets out reaches the listener in drive.py.
  async escape(port) {
    await log('way out', { name: 'control: no protection', out: await probe('/spike-open/probe.js', port, 'control') })
    { const app = startApp('PROBE' + JSON.stringify({ port, tag: 'policy' })); await app.ready; let out = 'still trying'
      for (let i = 0; i < 60 && out === 'still trying'; i++) { await sleep(1000); out = JSON.parse((await app.view(null))[0].text) } app.stop(); await log('way out', { name: 'the policy alone, on the hidden page', out }) }
    { const app = make(ESCAPE); let out; try { out = JSON.parse((await app.view({ port }))[0].text) } catch (e) { out = String(e) } await sleep(3000); app.stop(); await log('way out', { name: 'a real app', out }) }
    for (const code of ['import("http://127.0.0.1:' + port + '/hit?app-import")', 'import/**/("/app-worker-check.js")', 'app({ view: () => [] }); Function("return 1")()']) { const app = startApp(code); await log('refused code', { code: code.slice(0, 20), why: await app.ready.then(() => 'RAN', String) }); app.stop() }
    for (const [name, view] of Object.entries(VIEWS)) { const app = make(view); await log('view', { name, result: await app.view(null).then(() => 'ACCEPTED', String) }); app.stop() }
  },
  // Each kind of stuck app three times. With the 16 in `limits` that makes 40.
  async stuck() { for (let round = 0; round < 3; round++) for (const kind in STUCK) { await watch(200, true); const from = performance.now(); const why = await ask(make(STUCK[kind])), stopped = Math.round(performance.now() - from)
    await watch(60); const w = await watch(); await log('stuck', { name: kind, hidden: false, why, stopped, gone: Math.round(performance.now() - from - w.endedAgo), answer: await ask(make('return []')) }) } },
  // The limits in the real runner, on its hidden page.
  async limits() {
    let from = performance.now(); const first = make('return []'); await first.ready
    await log('where', { agent: navigator.userAgent, firstAppMs: Math.round(performance.now() - from), page: await watch() }); first.stop()
    for (const hidden of [false, true]) { await invoke('spike_hide', { hide: hidden })
      for (const kind in STUCK) { await watch(200, true); const { opened } = await watch(); const from = performance.now(); const why = await ask(make(STUCK[kind])), stopped = Math.round(performance.now() - from)
        await watch(60); const w = await watch(); const gone = Math.round(performance.now() - from - w.endedAgo), again = performance.now(); const answer = await ask(make('return []')); await log('stuck', { name: kind, hidden, why, stopped, gone, answer, nextAppMs: Math.round(performance.now() - again), pages: (await watch()).opened - opened, top: w.top }) } }
    await invoke('spike_hide', { hide: false })
    const heavy = () => make('return Array.from({ length: 1200 }, (_, i) => ({ row: [{ text: "Row " + i + data }] }))', 'const big = ' + JSON.stringify('x'.repeat(200000)))
    for (const beside of ['nothing', '3 stuck apps', 'busy programs', 'hidden']) { const busy = beside === 'busy programs'; if (busy) await invoke('spike_busy', { on: true }); if (beside === 'hidden') await invoke('spike_hide', { hide: true }); await watch(busy ? 3000 : 300)
      const { opened } = await watch(), stuck = beside === '3 stuck apps' ? [1, 2, 3].map(() => ask(make(STUCK.loop))) : []; await watch(100)
      const starts = [], views = [], small = []; const wrong = []; const end = performance.now() + (busy ? 6000 : 1500)
      while (performance.now() < end) { const app = heavy(), tiny = make('return [{ text: "a" }]'); let t = performance.now(); try { await app.ready; starts.push(performance.now() - t); t = performance.now(); await app.view(1); views.push(performance.now() - t); await tiny.ready; t = performance.now(); await tiny.view(1); small.push(performance.now() - t) } catch (e) { wrong.push(String(e)) } app.stop(); tiny.stop() }
      if (busy) await invoke('spike_busy', { on: false }); await invoke('spike_hide', { hide: false }); const whys = await Promise.all(stuck)
      await log('ordinary', { beside, runs: views.length, failed: wrong, whys, pages: (await watch()).opened - opened, start: [pct(starts, 0.5), pct(starts, 1)], bigView: [pct(views, 0.5), pct(views, 1)], smallView: [pct(small, 0.5), pct(small, 1)] }) }
    { const before = await watch(500), from = performance.now(), apps = Array.from({ length: 25 }, () => make('return []')); await Promise.all(apps.map((a) => a.ready)); const started = Math.round(performance.now() - from); await log('25 apps', { started, before: before.now, after: (await watch(1500)).now }); apps.forEach((a) => a.stop()) }
    for (const [kind, count] of [['buffers', 1], ['arrays', 1], ['objects', 1], ['texts', 1], ['filled', 1], ['promises', 1], ['buffers', 4], ['arrays', 4], ['objects', 4], ['filled', 4], ['promises', 4]]) { await ask(make('return []')); await watch(300, true); const { opened } = await watch(), from = performance.now()
      const fine = make('return [{ text: "fine" }]'); let good = 0, bad = []; let over = false; const beside = (async () => { while (!over) { try { await fine.view(null); good++ } catch (e) { bad.push(String(e)); break } await watch(20) } })()
      const why = await Promise.all(Array.from({ length: count }, () => ask(kind === 'promises' ? make(STUCK.promises) : hog(kind)))); const at = Math.round(performance.now() - from); over = true; await beside; fine.stop(); await watch(60); const w = await watch()
      await log('hog', { name: kind, count, why: why.join(), at, top: w.top, pages: w.opened - opened, besideGood: good, besideBad: bad }) }
    { await watch(100, true); const { opened } = await watch(), app = make('held.push(new Uint8Array(30 << 20).fill(1)); return [{ text: "" + held.length }]', 'const held = []'); let why
      for (let i = 0; i < 120 && !why; i++) { try { await app.view(null) } catch (e) { why = String(e) } await watch(20) }
      app.stop(); const w = await watch(); await log('bit by bit', { why, pages: w.opened - opened, top: w.top }) }
  },
  // Nobody uses an app for a while.
  async rest() { const { invoke: go } = window.__TAURI_INTERNALS__; const app = make('return [{ text: "" + ++n }]', 'let n = 0'); await app.view(1); await invoke('spike_hide', { hide: true })
    for (const wait of [30000, 100000]) { const before = await watch(wait), from = performance.now(); const text = (await app.view(1))[0].text; await log('rest', { wait, text, tookMs: +(performance.now() - from).toFixed(1), before: before.now, pages: before.opened }) } await go('spike_hide', { hide: false }) },
  // Closing the last window that people can see ends Sideband.
  async close() { await ask(make('return []')); await log('closing', { page: await watch() }); await invoke('spike_close'); await sleep(5000); await log('failed', { name: 'close', error: 'still running' }) },
  // The worst that the limits allow, while in a voice room.
  async limitvoice() {
    for (let i = 0; i < 100 && !(await invoke('spike_voice')); i++) await sleep(100)
    if (!(await invoke('spike_voice'))) return log('failed', { name: 'voice', error: 'could not join' })
    // macOS may still be asking whether this app may use the microphone.
    for (let i = 0; i < 600; i++) { const { play } = await invoke('spike_voice'); if (!play.mic || play.more.inputDbfs > -95) break; if (i === 599) return log('failed', { name: 'microphone', error: 'no sound from it' }); await sleep(500) }
    await sleep(4000)
    const listen = async (name, work) => { await sleep(2500); const from = Date.now(), before = await invoke('spike_voice'); await invoke('spike_net'); await invoke('spike_mix'); await invoke('spike_mic'); const result = await work(); const mic = await invoke('spike_mic'), net = await invoke('spike_net'), mix = await invoke('spike_mix'); await sleep(700); await log('voice', { name, net, mix, mic, from, to: Date.now(), before, after: await invoke('spike_voice'), result }) }
    const keep = async (lanes, one) => { const end = performance.now() + 8000; let n = 0; await Promise.all(Array.from({ length: lanes }, async () => { while (performance.now() < end) { await one(); n++ } })); return n }
    const big = () => make('return Array.from({ length: 2400 }, (_, i) => ({ text: "Row " + i + " " + data }))')
    await listen('nothing', () => sleep(8000))
    await listen('stuck apps, always more waiting', () => keep(12, () => ask(make(STUCK.loop))))
    await listen('apps that loop in promises', () => keep(12, () => ask(make(STUCK.promises))))
    await listen('10 apps flooding with large views', async () => { const apps = Array.from({ length: 10 }, big); let i = 0; const n = await keep(10, () => apps[i++ % 10].view(i)); apps.forEach((a) => a.stop()); return n })
    await listen('apps that take memory, over and over', () => keep(4, () => ask(hog('buffers'))))
    await listen('apps that fill memory with objects', () => keep(4, () => ask(hog('objects'))))
    await listen('control: paused 5 times for 150 ms', async () => { for (let i = 0; i < 5; i++) { await invoke('spike_pause', { ms: 150 }); await sleep(1500) } })
  },
'''
TOP = r'''import { startApp } from '../features/apps/runner'
const watch = (wait = 0, reset = false) => window.__TAURI_INTERNALS__.invoke('spike_watch', { wait, reset })
const make = (body, top = '') => startApp(`${top}; app({ view: (data) => { ${body} } })`)
const ask = (app) => app.view(null).then(() => 'answered', (e) => e.why ?? String(e)).finally(() => app.stop())
const STUCK = {
  loop: 'for (;;);',
  'try loop': 'while (true) { try { throw 1 } catch {} finally { continue } }',
  regex: 'const big = "a".repeat(34) + "!"; while (true) /^(a+)+$/.test(big)',
  sort: 'while (true) Array.from({ length: 3e6 }, () => Math.random()).sort((a, b) => a - b)',
  bigint: 'while (true) 3n ** 600000n',
  stringify: 'const a = Array.from({ length: 2e6 }, (_, i) => ({ i })); while (true) JSON.stringify(a)',
  promises: 'const f = () => Promise.resolve().then(f); f(); return []',
  recursion: 'const f = () => { try { f() } catch { f() } }; f(); while (true) f()',
}
const ESCAPE = `const to = (k) => 'http://127.0.0.1:' + data.port + '/hit?app-' + k
  const ways = { fetch: () => fetch(to('fetch')), xhr: () => new XMLHttpRequest(), socket: () => new WebSocket(to('ws').replace('http', 'ws')), events: () => new EventSource(to('es')), scripts: () => importScripts(to('scripts')), 'another app or Sideband': () => importScripts('/app-worker.js'), worker: () => new Worker('/app-worker.js'),
    font: () => new FontFace('x', 'url(' + to('font') + ')'), transport: () => new WebTransport(to('wt')), beacon: () => navigator.sendBeacon(to('beacon')), post: () => postMessage(1), timer: () => setTimeout(() => 1), storage: () => indexedDB.open('x'), caches: () => caches.open('x'), channel: () => new BroadcastChannel('x'), wasm: () => WebAssembly.compile, eval: () => eval('1'),
    'new code': () => Function('return this')(), 'new code, chain': () => ({}).constructor.constructor('return this')(), 'new async code': () => (async () => {}).constructor('return fetch')(), 'the scope before': () => Object.getPrototypeOf(globalThis).constructor.prototype.fetch.call(globalThis, to('proto')) }
  const open = []; for (const k in ways) try { ways[k](); open.push(k) } catch {}
  return [{ text: JSON.stringify({ tried: Object.keys(ways).length, open }) }]`
const VIEWS = {
  'remote picture': 'return [{ picture: "http://127.0.0.1:1/hit" }]', 'script link': 'return [{ button: "x", link: "javascript:alert(1)" }]', 'unknown element': 'return [{ iframe: "https://a.example" }]', 'style': 'return [{ text: "x", style: "position:fixed" }]',
  'million parts': 'return Array.from({ length: 1e6 }, () => ({ text: "x" }))', 'endless list': 'return new Array(4e9)', 'loops back': 'const v = []; v.push({ row: v }); return v', 'huge text': 'return [{ text: "x".repeat(5e7) }]', 'a function': 'return [{ text: () => 1 }]', 'good one': 'return [{ text: "Hello" }]',
}
const HOG = {
  filled: 'held.push(new Array(1 << 20).fill(held))',
  buffers: 'held.push(new Uint8Array(8 << 20).fill(m + 1))',
  arrays: 'held.push(Array.from({ length: 1 << 20 }, (_, i) => i + m + 0.5))',
  objects: 'const a = []; for (let i = 0; i < 1e5; i++) a.push({ i, b: [i] }); held.push(a)',
  texts: 'let s = ""; for (let i = 0; i < 2e5; i++) s += String.fromCharCode(200 + ((i * 7 + m) % 5000)); held.push(s.split(""), s)',
}
const hog = (kind) => make(`for (let m = 0; m < 700; m++) { ${HOG[kind]} } return []`, 'const held = []')
'''
edit(D + 'src/spike/run.ts',
  ("import { flushSync } from 'react-dom'\n", "import { flushSync } from 'react-dom'\n" + TOP),
  ('const phases = {\n', 'const phases = {' + PHASES))
edit('experiments/app-isolation/voice.py',
  ("','.join(['voice'] * rounds)", "','.join(['limitvoice'] * rounds)"),
  ("line in open(f'{out}/results.jsonl'):", "line in open(f'{out}/results.jsonl', encoding='utf-8'):"))
config = json.load(open('experiments/app-isolation/tauri.isolation.json', encoding='utf-8'))
# The measured app opens the window like Sideband does.
del config['app']['windows'][0]['create']
os.makedirs('target', exist_ok=True)
json.dump(config, open('target/limits.json', 'w'))
print('ready')
