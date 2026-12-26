'use strict'
// The hidden page that apps run on. It gives every app a worker and passes
// questions and answers on. src-tauri/src/apps/runner.rs decides everything
// else, and ends this page's process when an app takes too much.
;(() => {
  const { invoke } = window.__TAURI_INTERNALS__
  const workers = new Map()

  const open = (app) => {
    const worker = new Worker('/app-worker.js')
    const asked = { n: 0, worker }
    const answer = (reply) => {
      const { n } = asked
      asked.n = 0
      if (n) void invoke('app_page_answered', { n, ...reply })
    }
    worker.onmessage = ({ data }) => {
      if (!data || data.n !== asked.n) return
      if (typeof data.ok === 'string') answer({ ok: data.ok })
      else answer({ error: typeof data.error === 'string' ? data.error : 'The app failed.' })
    }
    worker.onerror = (event) => {
      event.preventDefault()
      answer({ error: 'The app couldn’t run.' })
    }
    workers.set(app, asked)
    return asked
  }

  window.tellApps = ({ n, app, question, end }) => {
    if (end) {
      workers.get(end)?.worker.terminate()
      workers.delete(end)
      return
    }
    const asked = workers.get(app) ?? open(app)
    asked.n = n
    asked.worker.postMessage({ n, question })
  }
  void invoke('app_page_ready', { page: Number(location.search.slice(1)) })
})()
