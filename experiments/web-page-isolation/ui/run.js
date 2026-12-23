// Stands in for Sideband's own window. It says "beat" all the time, so a freeze shows.
const call = (c, a) => window.__TAURI_INTERNALS__.invoke(c, a)
const wild = []
window.put = (url) => { const f = document.createElement('iframe'); f.sandbox = 'allow-scripts'; f.src = url; document.body.append(f) }
window.clear = () => document.querySelectorAll('iframe').forEach((f) => f.remove())
addEventListener('message', (e) => { if (e.data?.echo !== undefined) e.source.postMessage({ echo: e.data.echo }, '*'); else wild.push(e.data) })
let last = performance.now()
setInterval(() => { const now = performance.now(); call('beat', { late: now - last - 20 }); last = now }, 20)
call('secret', { from: 'main' })
call('ready')
