'use strict'
// Runs before any app code and removes everything but the language. From the
// isolation test. The policy on this file allows one more script: the app.
;(() => {
  const load = self.importScripts.bind(self), post = self.postMessage.bind(self), listen = self.addEventListener.bind(self)
  const file = self.location.search.slice(1)
  const { ownKeys, getPrototypeOf, apply } = Reflect
  const isArray = Array.isArray, Str = String, has = Object.prototype.hasOwnProperty, quote = JSON.stringify
  const keep = { __proto__: null }
  for (const k of 'Object Function Array String Number Boolean Symbol BigInt Math JSON Map Set WeakMap WeakSet Promise Error TypeError RangeError SyntaxError ReferenceError EvalError URIError AggregateError RegExp Reflect Proxy Date Intl Iterator ArrayBuffer Uint8Array Float64Array parseInt parseFloat isNaN isFinite undefined NaN Infinity globalThis encodeURIComponent decodeURIComponent'.split(' ')) keep[k] = true
  for (let o = self; o && o !== Object.prototype; o = getPrototypeOf(o)) for (const k of ownKeys(o)) if (typeof k !== 'string' || !keep[k]) try { delete o[k] } catch {}
  // The test room can move the clock, and apps must notice.
  let ahead = 0
  const Real = Date, now = Date.now
  class Moved extends Real { constructor(...a) { if (a.length) super(...a); else super(now() + ahead) } static now() { return now() + ahead } }
  Object.defineProperty(Moved.prototype, 'constructor', { value: Moved })
  globalThis.Date = Moved
  let definition
  Object.defineProperty(globalThis, 'app', { value: (d) => { definition = d } })
  // Everything the app returns is copied, counted and limited here.
  const encode = (root) => {
    let nodes = 0
    const walk = (v, depth) => {
      if (++nodes > 20000) throw 'The view has too many parts.'
      if (depth > 60) throw 'The view is nested too deeply.'
      let out
      if (v === null || v === undefined || typeof v === 'boolean') out = v === true ? 'true' : v === false ? 'false' : 'null'
      else if (typeof v === 'number') out = v === v && v - v === 0 ? '' + v : 'null'
      else if (typeof v === 'string') { if (v.length > 20000) throw 'A text is too long.'; out = apply(quote, null, [v]) }
      else if (typeof v !== 'object') throw 'A view can only hold data.'
      else if (isArray(v)) { out = '['; for (let i = 0; i < v.length; i++) out += (i ? ',' : '') + walk(v[i], depth + 1); out += ']' }
      else { out = '{'; let first = true; for (const k in v) if (apply(has, v, [k])) { out += (first ? '' : ',') + apply(quote, null, [k]) + ':' + walk(v[k], depth + 1); first = false } out += '}' }
      if (out.length > 1048576) throw 'The view is too large.'
      return out
    }
    return walk(root, 0)
  }
  let failed
  listen('message', (event) => {
    const { n, message } = event.data
    if (typeof message.ahead === 'number') ahead = message.ahead
    let reply
    try { if (failed) throw failed; reply = { n, json: encode(definition.handle(message)) } }
    catch (e) { let why = 'The app failed.', at = ''; try { why = typeof e === 'string' ? e : Str((e && e.message) || e); at = e && typeof e.stack === 'string' ? e.stack.slice(0, 4000) : '' } catch {} reply = { n, error: why, at } }
    post(reply)
  })
  try { load('/app-worker/' + file + '.js') } catch (e) { failed = e }
})()
