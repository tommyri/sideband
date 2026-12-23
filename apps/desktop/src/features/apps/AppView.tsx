/* PROOF OF CONCEPT, never merged. One view of an app: asks it for a picture,
   draws that, and carries presses back. */
/* eslint-disable */
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { keepPersonal, readPersonal, said, type Look } from './api'
import { Draw, HostContext, type Host } from './draw'
import { AppError, borrow, findLine, type AppWorker } from './worker'

export function AppView({ server, scope, hash, view, look, change, ahead = 0, map, broke }: {
  server: string
  /** Whose app this is: keeps workers and personal values apart. */
  scope: string
  hash: string
  view: 'line' | 'card' | 'room'
  look: Look
  change: (changes: any[]) => Promise<unknown>
  /** How far a test room has moved the clock. */
  ahead?: number
  map?: string
  broke?: (why: string) => void
}) {
  const box = useRef<HTMLDivElement>(null), worker = useRef<AppWorker | null>(null), place = useRef('')
  const [size, setSize] = useState({ w: 0, h: 0 }), [tree, setTree] = useState<any>(null), [error, setError] = useState(''), [refused, setRefused] = useState(''), [turn, setTurn] = useState(0)
  const latest = useRef({ look, size, ahead, change, map, broke }); latest.current = { look, size, ahead, change, map, broke }
  const live = useRef({ stop: () => {} }), busy = useRef(false), dirty = useRef(false)

  function fail(e: unknown) {
    const where = e instanceof AppError ? findLine(e.at, latest.current.map) : '', why = where ? `${where} ${said(e)}` : said(e)
    setError(why); latest.current.broke?.(why)
  }
  const input = () => ({ place: place.current, view, look: latest.current.look, size: latest.current.size, ahead: latest.current.ahead, personal: readPersonal(scope) })
  function show(r: { tree?: any; moving?: boolean; every?: number }) {
    setTree(r.tree); setError('')
    live.current.stop()
    if (r.moving) {
      let last = performance.now()
      const id = requestAnimationFrame(async function step(now) {
        const w = worker.current
        if (!w || busy.current) { frame = requestAnimationFrame(step); return }
        const seconds = Math.min(0.1, (now - last) / 1000)
        try { const next = await w.call({ kind: 'frame', place: place.current, seconds, ahead: latest.current.ahead }); if (stopped) return; last = now; if (next.moving) { setTree(next.tree); frame = requestAnimationFrame(step) } else show(next) } catch (e) { if (!stopped) fail(e) }
      })
      let frame = id, stopped = false
      live.current.stop = () => { stopped = true; cancelAnimationFrame(frame) }
    } else if (r.every) {
      const t = window.setTimeout(() => void draw(), r.every - ((Date.now() + latest.current.ahead) % r.every) + 5)
      live.current.stop = () => clearTimeout(t)
    }
  }
  async function draw() {
    const w = worker.current
    if (!w || !latest.current.size.w) return
    if (busy.current) { dirty.current = true; return }
    busy.current = true
    try { do { dirty.current = false; const r = await w.call({ kind: 'draw', ...input() }); if (w === worker.current) show(r) } while (dirty.current && w === worker.current) } catch (e) { if (w === worker.current) fail(e) } finally { busy.current = false }
  }
  useLayoutEffect(() => {
    const measure = () => { const { clientWidth: w, clientHeight: h } = box.current!; setSize((old) => (old.w === w && old.h === h ? old : { w, h })) }
    measure()
    const watch = new ResizeObserver(measure); watch.observe(box.current!)
    return () => watch.disconnect()
  }, [])
  useEffect(() => {
    const held = borrow(scope, hash), name = `${view}:${crypto.randomUUID()}`
    worker.current = held.worker; place.current = name; busy.current = false
    setTurn((t) => t + 1)
    return () => { live.current.stop(); worker.current = null; held.worker.call({ kind: 'close', place: name }).catch(() => {}); held.give() }
  }, [scope, hash, view])
  // Height only matters to a room. Elsewhere it follows from what is drawn.
  useEffect(() => { void draw() }, [turn, look, size.w, view === 'room' ? size.h : 0, ahead])

  const run = async (fn: any, args: any[]) => worker.current!.call({ kind: 'event', place: place.current, fn: fn?.$f, args, ahead: latest.current.ahead })
  const host: Host = {
    server, me: look.me.id, members: look.members,
    ask: async (fn, ...args) => { try { return (await run(fn, args)).value } catch (e) { fail(e); return undefined } },
    fire: async (fn, ...args) => {
      if (!worker.current || !fn?.$f) return {}
      setRefused('')
      try {
        const r = await run(fn, args)
        // It was drawn again meanwhile, so that button is no longer there.
        if (r.gone) { void draw(); return {} }
        keepPersonal(scope, r.personal ?? {})
        if (r.changes?.length) {
          try { await latest.current.change(r.changes) } catch (e) {
            await worker.current?.call({ kind: 'undo', place: place.current })
            void draw(); setRefused(said(e))
            return { refused: said(e) }
          }
        }
        void draw()
        return { value: r.value }
      } catch (e) { fail(e); return {} }
    },
  }
  return (
    <div ref={box} className={`sb-app sb-${view}`}>
      <HostContext value={host}><Draw node={tree} /></HostContext>
      {error && <div className="sb-broke" role="alert"><strong>{view === 'line' ? 'Stopped' : 'This app ran into a problem'}</strong>{view !== 'line' && <><code>{error}</code><button type="button" className="button secondary" onClick={() => { setError(''); void draw() }}>Try again</button></>}</div>}
      {refused && !error && view === 'room' && <button type="button" className="sb-refused" onClick={() => setRefused('')}><span role="alert">{refused}</span></button>}
    </div>
  )
}
