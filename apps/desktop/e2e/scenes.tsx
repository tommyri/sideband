// A page to try apps on, without a server: http://localhost:1420/e2e/scenes.html.
// Apps run in the real worker, and Sideband's own code draws them. Only native
// code and the server are made up. scenes.mjs tests it.
/* eslint-disable react-refresh/only-export-components -- a page, not a module */
import { StrictMode, useCallback, useEffect, useMemo, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { AppPlace } from '../src/features/apps/AppPlace'
import type { Data } from '../src/features/apps/check'
import { useVoiceStore } from '../src/features/voice/store'
import ocean from './apps/ocean.js?raw'
import pip from './apps/pip.js?raw'
import power from './apps/power.js?raw'
import '../src/styles.css'
import '../src/features/channels/participant-avatar.css'

const SERVER = 'night-shift'
const NAMES =
  'Mina Owen Jules Alex Amira Ben Cleo Dina Eli Freya Gus Hana Ivo Kai Lena Milo Nora Otto Pia Noah'.split(
    ' ',
  )
const members = NAMES.map((name) => ({ id: name.toLowerCase(), name }))
const rounds = (...points: number[]) =>
  points.map((points, i) => ({ answer: `Answer ${i + 1}`, points }))
const START: Record<string, Data> = {
  me: 'alex',
  now: Date.UTC(2026, 11, 28, 17, 40),
  fed: Date.UTC(2026, 11, 28, 7, 12),
  by: 'Mina',
  note: '',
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
const APPS = { pip: ['Pip', pip], power: ['Power', power], ocean: ['Krillion', ocean] } as const

// Native code, made up. It keeps the time limit, and one worker for each app.
const running = new Map<string, Worker>()
let count = 0
const failure = (why: string, message: string) => ({ why, message })
const ask = (app: string, question: unknown) =>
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
const world = { asked: 0, profiles: [] as string[], refuses: false }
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
Object.assign(window, {
  isTauri: true,
  world,
  __TAURI_INTERNALS__: {
    invoke: async (command: string, args: Record<string, string>) => commands[command]?.(args),
  },
})
useVoiceStore.setState({
  views: {
    [SERVER]: {
      ownUserId: 'alex',
      participants: [],
      members: members.map(({ id, name }) => ({ id, username: id, displayName: name })),
    },
  } as never,
})

const asked = new URLSearchParams(location.search)
const Choice = <T extends string>({
  of,
  now,
  set,
}: {
  of: readonly T[]
  now: T
  set: (to: T) => void
}) =>
  of.map((name) => (
    <button
      key={name}
      type="button"
      className="app-button"
      aria-pressed={now === name}
      onClick={() => set(name)}
    >
      {name}
    </button>
  ))

function Page() {
  const [name, setName] = useState((asked.get('app') ?? 'pip') as keyof typeof APPS)
  const [where, setWhere] = useState((asked.get('where') ?? 'room') as 'room' | 'card' | 'beside')
  const [saved, setSaved] = useState(START)
  const [many, setMany] = useState(asked.has('many'))
  const [server, setServer] = useState(
    (asked.get('server') ?? 'quick') as 'quick' | 'slow' | 'fails',
  )
  const [talks, setTalks] = useState(true)
  const [offline, setOffline] = useState(asked.has('offline'))
  const [light, setLight] = useState(asked.has('light'))
  const [profile, setProfile] = useState('')
  const bare = asked.has('bare')
  const own = asked.get('code')

  useEffect(() => {
    document.documentElement.dataset.theme = light ? 'light' : 'dark'
  }, [light])
  useEffect(() => {
    useVoiceStore.setState({ speaking: { [SERVER]: talks ? ['owen', 'freya'] : [] } })
  }, [talks])
  const data = useMemo(
    () => ({ ...saved, where, members: many ? members : members.slice(0, 4) }),
    [saved, where, many],
  )
  const save = useCallback(
    async (changes: Data) => {
      await new Promise((done) => setTimeout(done, server === 'quick' ? 60 : 1500))
      if (server === 'fails') throw new Error('No answer')
      for (const { set, to } of changes as { set: string; to: Data }[])
        setSaved((old) => ({ ...old, [set]: to }))
    },
    [server],
  )
  const openProfile = useCallback((user: string) => {
    world.profiles.push(user)
    setProfile(user)
  }, [])
  const [title, code] = APPS[name]
  const size = {
    room: { flex: 1, minHeight: 0 },
    card: { padding: 24 },
    beside: { width: 386, flex: 1, minHeight: 0 },
  }
  Object.assign(world, {
    change: (key: string, to: Data) => setSaved((old) => ({ ...old, [key]: to })),
  })
  return (
    <main
      style={{ display: 'flex', flexDirection: 'column', height: '100%', background: 'var(--bg)' }}
    >
      {!bare && (
        <nav style={{ display: 'flex', flexWrap: 'wrap', gap: 8, padding: 12 }}>
          <Choice of={['pip', 'power', 'ocean']} now={name} set={setName} />
          <Choice of={['room', 'card', 'beside']} now={where} set={setWhere} />
          <Choice of={['quick', 'slow', 'fails']} now={server} set={setServer} />
          <Choice
            of={['Twenty people']}
            now={many ? 'Twenty people' : ''}
            set={() => setMany(!many)}
          />
          <Choice of={['Talking']} now={talks ? 'Talking' : ''} set={() => setTalks(!talks)} />
          <Choice
            of={['Offline']}
            now={offline ? 'Offline' : ''}
            set={() => setOffline(!offline)}
          />
          <Choice of={['Light']} now={light ? 'Light' : ''} set={() => setLight(!light)} />
          <Choice of={['Start over']} now="" set={() => setSaved(START)} />
          {profile && <span style={{ alignSelf: 'center' }}>Opens the profile of {profile}</span>}
        </nav>
      )}
      <div style={size[where]}>
        <AppPlace
          key={name + where}
          server={SERVER}
          id={name}
          name={title}
          code={own ?? code}
          data={data}
          where={where}
          save={save}
          openProfile={openProfile}
          offline={offline}
          addedBy={{ name: 'Owen', message: () => openProfile('message owen') }}
        />
      </div>
    </main>
  )
}
createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <Page />
  </StrictMode>,
)
