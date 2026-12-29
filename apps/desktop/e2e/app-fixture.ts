// What the two pages for trying apps share (scenes.html and places.html): three
// apps, their data, and native code that is made up but runs apps for real.
import type { Data } from '../src/features/apps/check'
import type { InstalledApp } from '../src/features/apps/installed'
import ocean from './apps/ocean.js?raw'
import pip from './apps/pip.js?raw'
import power from './apps/power.js?raw'

const NAMES =
  'Mina Owen Jules Alex Amira Ben Cleo Dina Eli Freya Gus Hana Ivo Kai Lena Milo Nora Otto Pia Noah'
export const members = NAMES.split(' ').map((name) => ({ id: name.toLowerCase(), name }))
const rounds = (...points: number[]) =>
  points.map((points, i) => ({ answer: `Answer ${i + 1}`, points }))
const at = (day: number, hour: number, minute: number) => Date.UTC(2026, 11, day, hour - 1, minute)
export const START: Record<string, Data> = {
  me: 'alex',
  now: at(28, 18, 40),
  fed: at(28, 8, 12),
  by: 'Mina',
  note: '',
  log: [
    { at: at(28, 8, 12), who: 'mina', what: 'Breakfast', berries: 5 },
    { at: at(28, 7, 40), who: 'jules', what: 'Played with a ball' },
    { at: at(28, 0, 31), who: 'owen', what: 'Said good night' },
    { at: at(27, 19, 5), who: 'noah', what: 'Dinner', berries: 4 },
    { at: at(27, 9, 20), who: 'alex', what: 'Breakfast', berries: 5 },
    { at: at(26, 20, 14), who: 'owen', what: 'Dinner, and a story', berries: 6 },
    { at: at(26, 10, 2), who: 'mina', what: 'Breakfast', berries: 3 },
  ],
  prices: [
    62, 48, 31, 29, 33, 47, 78, 121, 138, 116, 92, 81, 74, 70, 76, 95, 132, 167, 171, 149, 118, 96,
    80, 68,
  ],
  dives: [
    { id: 'mina', name: 'Mina', rounds: rounds(30, 30, 85, 30, 85, 10, 30) },
    { id: 'owen', name: 'Owen', rounds: rounds(10, 30, 10, 30, 30, 10, 10) },
    { id: 'jules', name: 'Jules', rounds: rounds(85, 30, 85, 100, 30, 85, 30) },
    { id: 'alex', name: 'Alex', rounds: rounds(0, 30, 85, 30, 10, 10, 10) },
    { id: 'noah', name: 'Noah', rounds: rounds(10, 30, 30, 30, 30, 100, 10) },
  ],
}

const icon = (color: string, inside: string) =>
  'data:image/svg+xml,' +
  encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48"><path fill="${color}" d="M0 0h48v48H0z"/>${inside}</svg>`,
  )
type Example = Pick<InstalledApp, 'name' | 'code' | 'places' | 'icon'>
export const APPS = {
  pip: {
    name: 'Pip',
    code: pip,
    places: ['line', 'card', 'beside', 'room'],
    icon: icon(
      '#5d4d95',
      `<path fill="#7d6bb8" d="M10 6l8 6h12l8-6-1 32a13 13 0 0 1-26 0z"/>
      <ellipse cx="24" cy="37" rx="9" ry="9" fill="#cfc3ee"/>
      <g fill="#e9e2fb"><circle cx="17" cy="20" r="8"/><circle cx="31" cy="20" r="8"/></g>
      <g fill="#2a2342"><circle cx="18" cy="21" r="4"/><circle cx="30" cy="21" r="4"/></g>
      <path fill="#f2a65a" d="M21 25h6l-3 6z"/>`,
    ),
  },
  power: {
    name: 'Power',
    code: power,
    places: ['line', 'card', 'room'],
    icon: icon('#1d4a4a', '<path fill="#ffcf70" d="M28 7L13 27h9l-3 14 16-21h-10z"/>'),
  },
  ocean: {
    name: 'Krillion',
    code: ocean,
    places: ['line', 'card', 'beside', 'room'],
    icon: icon(
      '#174866',
      '<path fill="#ff8f7a" d="M9 21c10-9 24-7 29 5-3 7-9 11-16 11 5-4 5-9 0-10-4-1-9-2-13-6z"/>',
    ),
  },
} satisfies Record<string, Example>

type Changes = { set: string; to: Data }[]
export const applied = (old: Record<string, Data>, changes: Data) =>
  (changes as Changes).reduce((data, { set, to }) => ({ ...data, [set]: to }), old)

/** It keeps the time limit, and one worker for each app. */
export function madeUpNative(world: { asked: number; refuses: boolean }) {
  const running = new Map<string, Worker>()
  let count = 0
  const failure = (why: string, message: string) => ({ why, message })
  const send = (app: string, question: unknown) =>
    new Promise<string>((resolve, reject) => {
      const worker = running.get(app)
      if (!worker) return reject(failure('failed', 'The app was stopped.'))
      const n = ++count
      const late = setTimeout(() => {
        worker.terminate()
        running.delete(app)
        reject(failure('time', 'The app took too long.'))
      }, 1000)
      const answer = ({ data }: MessageEvent) => {
        if (data.n !== n) return
        clearTimeout(late)
        worker.removeEventListener('message', answer)
        if (typeof data.ok === 'string') resolve(data.ok)
        else reject(failure('failed', data.error))
      }
      worker.addEventListener('message', answer)
      worker.postMessage({ n, question })
    })
  // An app gets one question at a time, as from the real native code.
  const queues = new Map<string, Promise<unknown>>()
  const ask = (app: string, question: unknown) => {
    const next = (queues.get(app) ?? Promise.resolve()).then(() => send(app, question))
    queues.set(
      app,
      next.catch(() => {}),
    )
    return next
  }
  const commands: Record<string, (args: Record<string, string>) => unknown> = {
    start_app({ app, code }) {
      if (world.refuses) throw failure('unavailable', 'They need Windows 11 version 24H2 or later.')
      running.set(app!, new Worker('/app-worker.js'))
      return ask(app!, { kind: 'start', code })
    },
    ask_app({ app, question }) {
      world.asked++
      return ask(app!, question)
    },
    stop_app({ app }) {
      running.get(app!)?.terminate()
      running.delete(app!)
    },
  }
  return commands
}
