'use strict'
// Runs one app, alone. It is a classic script, so it runs before any app code.
//
// It removes everything but plain JavaScript, then runs the code it is given.
// The policy in app-worker-policy.txt is the second layer. Without that policy
// it refuses to run anything. app-host.js sends one question at a time and gets
// text back. docs/plan/07-sideband-apps.md has the reasons.
//
// App code must only run while it answers a question, or Sideband can't limit
// it. So an answer waits until the app's promises have settled, and nothing is
// left that could wake the app up later.
;(() => {
  // Every value counts, also numbers. A scene of 1,000 shapes has about 10,000.
  const PARTS = 20000
  const DEPTH = 40
  const TEXT = 4000
  const SIZE = 262144
  // The language itself. Everything else a worker has is removed.
  const LANGUAGE =
    'Object Function Array String Number Boolean Symbol BigInt Math JSON Map Set WeakMap WeakSet ' +
    'Promise Error TypeError RangeError SyntaxError ReferenceError EvalError URIError ' +
    'AggregateError RegExp Reflect Proxy Date Intl Iterator ArrayBuffer Uint8Array Float64Array ' +
    'parseInt parseFloat isNaN isFinite undefined NaN Infinity globalThis encodeURIComponent ' +
    'decodeURIComponent'
  // Two numbers that Chromium won't let go of.
  const HARMLESS = 'TEMPORARY PERSISTENT'

  // The app can change what these names mean later, so keep the originals.
  const load = self.importScripts.bind(self)
  const post = self.postMessage.bind(self)
  const listen = self.addEventListener.bind(self)
  const { port1: here, port2: there } = new MessageChannel()
  const later = there.postMessage.bind(there)
  const run = self.eval
  const { apply, getPrototypeOf, ownKeys } = Reflect
  const { isArray } = Array
  const { freeze, defineProperty, prototype: plain } = Object
  const { hasOwnProperty } = plain
  const { slice } = String.prototype
  const { test } = RegExp.prototype
  const { stringify } = JSON
  const text = String

  const isProtected = () => {
    try {
      load('/app-worker-check.js')
      return false
    } catch {
      return true
    }
  }
  const names = (list) => {
    const set = { __proto__: null }
    for (const name of list.split(' ')) set[name] = true
    return set
  }
  const removeTheRest = () => {
    const keep = names(LANGUAGE)
    const harmless = names(HARMLESS)
    let left = ''
    for (let from = self; from && from !== plain; from = getPrototypeOf(from))
      for (const name of ownKeys(from)) {
        if (typeof name === 'string' && keep[name]) continue
        let gone = false
        try {
          gone = delete from[name]
        } catch {
          // Counted below.
        }
        if (!gone && !(typeof name === 'string' && harmless[name])) left += ' ' + text(name)
      }
    return left
  }

  // Code that is made from text could use import(), which finishes later.
  const removeNewCode = () => {
    const refuse = function () {
      throw new TypeError('An app can’t make new code while it runs.')
    }
    refuse.prototype = Function.prototype
    const kinds = [function () {}, function* () {}, async function () {}, async function* () {}]
    for (const kind of kinds) defineProperty(getPrototypeOf(kind), 'constructor', { value: refuse })
    defineProperty(globalThis, 'Function', { value: refuse })
  }
  // import(), import.meta and the like, also with a comment in between. It can
  // find the word in a text too, so the message says what to change.
  const IMPORT = /(?:^|[^.]|\.\.\.)\bimport\s*(?:[(/<-]|\.\s*[a-z/<-])/

  // Copies what the app returned into text, and counts while doing so.
  const encode = (value) => {
    let parts = 0
    let size = 0
    const add = (piece) => {
      size += piece.length
      if (size > SIZE) throw 'That is too large.'
      return piece
    }
    const copy = (from, depth) => {
      if (++parts > PARTS) throw 'That has too many parts.'
      if (depth > DEPTH) throw 'That is nested too deep.'
      if (from === null || from === undefined) return add('null')
      if (typeof from === 'boolean') return add(from ? 'true' : 'false')
      if (typeof from === 'number') return add(from - from === 0 ? '' + from : 'null')
      if (typeof from === 'string') {
        if (from.length > TEXT) throw 'A text is too long.'
        return add(stringify(from))
      }
      if (typeof from !== 'object') throw 'Only data can be returned, not a ' + typeof from + '.'
      let out = ''
      if (isArray(from)) {
        const { length } = from
        for (let i = 0; i < length; i++) out += (i ? ',' : '') + copy(from[i], depth + 1)
        return add('[') + out + ']'
      }
      const kind = getPrototypeOf(from)
      if (kind !== plain && kind !== null)
        throw 'Only plain data can be returned, not a class or a promise.'
      for (const name in from) {
        if (!apply(hasOwnProperty, from, [name])) continue
        if (name.length > TEXT) throw 'A name is too long.'
        out += (out ? ',' : '') + add(stringify(name)) + ':' + copy(from[name], depth + 1)
      }
      return add('{') + out + '}'
    }
    return copy(value, 0)
  }

  let app
  let broken = ''
  if (!isProtected()) broken = 'Apps can’t run here: the protection around them is missing.'
  const left = removeTheRest()
  if (left && !broken) broken = 'Apps can’t run here: something couldn’t be removed:' + left
  removeNewCode()
  if (!broken)
    defineProperty(globalThis, 'app', {
      value: freeze((definition) => {
        if (app) throw new TypeError('Call app() once.')
        app = definition
      }),
    })

  const own = (kind, all, name) => {
    if (!all || !apply(hasOwnProperty, all, [name]))
      throw 'The app has no ' + kind + ' called ' + name + '.'
    return all[name]
  }
  const answer = (question) => {
    if (broken) throw broken
    switch (question.kind) {
      case 'start':
        if (apply(test, IMPORT, [question.code]))
          throw 'An app can’t use import. If the word is in a text, don’t put ( or . right after it.'
        run(question.code + '\n//# sourceURL=app.js')
        if (!app) throw 'The app never called app().'
        return null
      case 'view':
        return app.view(question.data)
      case 'act': {
        const { actions } = app
        own('action', actions, question.name)
        return actions[question.name](question.data, question.value)
      }
      case 'form': {
        const { check, reads, ...form } = own('form', app.forms, question.name)
        return { ...form, check: typeof check === 'function', reads: typeof reads === 'function' }
      }
      case 'check':
        return own('form', app.forms, question.name).check(
          question.value,
          question.data,
          question.kept,
        )
      case 'read':
        return own('form', app.forms, question.name).reads(question.value, question.data)
    }
  }
  let reply
  here.onmessage = () => post(reply)
  const take = ({ n, question }) => {
    try {
      reply = { n, ok: encode(answer(question)) }
    } catch (error) {
      let why = 'The app failed.'
      try {
        why = typeof error === 'string' ? error : text(error && error.message)
      } catch {
        // An error can be made to fail as well.
      }
      reply = { n, error: apply(slice, why, [0, 500]) }
    }
    // The app's promises run first.
    later(0)
  }
  listen('message', ({ data }) => take(data))
})()
