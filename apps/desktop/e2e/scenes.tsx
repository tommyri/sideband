// A page to try apps on, without a server: http://localhost:1420/e2e/scenes.html.
// Apps run in the real worker, and Sideband's own code draws them. Only native
// code and the server are made up. scenes.mjs tests it.
/* eslint-disable react-refresh/only-export-components -- a page, not a module */
import { StrictMode, useCallback, useEffect, useMemo, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { AppPlace } from '../src/features/apps/AppPlace'
import type { Data } from '../src/features/apps/check'
import { useVoiceStore } from '../src/features/voice/store'
import { applied, APPS, madeUpNative, members, START } from './app-fixture'
import '../src/styles.css'
import '../src/features/channels/participant-avatar.css'

const SERVER = 'night-shift'
const world = { asked: 0, profiles: [] as string[], refuses: false }
const commands = madeUpNative(world)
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
      setSaved((old) => applied(old, changes))
    },
    [server],
  )
  const openProfile = useCallback((user: string) => {
    world.profiles.push(user)
    setProfile(user)
  }, [])
  const { name: title, code } = APPS[name]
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
