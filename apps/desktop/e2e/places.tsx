// All of Sideband with three apps in it, without a server:
// http://localhost:1420/e2e/places.html. Apps run in the real worker. Only
// native code, the server and its members are made up. places.mjs tests it.
import { POSTS, world } from './places-native'
import '../src/features/display/display.css'
import App from '../src/App'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import type { Data } from '../src/features/apps/check'
import { setApps } from '../src/features/apps/installed'
import { installDisplay } from '../src/features/display/preferences'
import '../src/styles.css'
import { applied, APPS, members, START } from './app-fixture'

const SERVER = 'night'
let data: Record<string, Data> = { ...START, me: 'jules', members: members.slice(0, 4) }
const state = Object.assign(world, {
  fails: false,
  saved: 0,
  change: (key: string, to: Data) => {
    data = { ...data, [key]: to }
    show()
  },
  remove: () => setApps(SERVER, []),
})
const show = () =>
  setApps(
    SERVER,
    Object.entries(APPS).map(([id, app]) => ({ id, ...app, data, save, addedBy: 'owen' })),
    POSTS,
  )
/** One place changes it, and every other place shows it. */
async function save(changes: Data) {
  await new Promise((done) => setTimeout(done, 60))
  if (state.fails) throw new Error('No answer')
  state.saved++
  data = applied(data, changes)
  show()
}
Object.assign(window, { world: state })
show()
installDisplay()
createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
)
