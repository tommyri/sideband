import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { Check, ChevronRight, House, LayoutGrid, List, Monitor, Plus, Users } from 'lucide-react'
import type { ServerSummary } from '../../lib/bindings'
import welcome from '../../assets/home-welcome.png'
import { serverName } from '../../lib/serverName'
import { useAppStore } from '../../store/app-store'
import { useVoiceStore, refreshVoice } from '../voice/store'
import { ServerNotices } from '../onboarding/ServerNotices'
import { PairingDialog } from '../profile/pairing/PairingDialog'
import {
  membership,
  sameTarget,
  useStartupPreference,
  type StartupTarget,
} from '../startup/preference'
import { handle } from './accounts'
import { Cover, Identity, Member, Modal } from './HomeControls'
import { HomeProfiles } from './HomeProfiles'
import { StatsIcon } from '../stats/StatsIcon'
import { ReviewOffer } from '../stats/review/ReviewRow'
import { returnedFromStats } from '../stats/returning'
import { useServerActions } from './ServerActions'
import './home.css'

const layoutKey = 'sideband.home.layout'
type Layout = 'list' | 'cards'
function readLayout(): Layout {
  try {
    return localStorage.getItem(layoutKey) === 'list' ? 'list' : 'cards'
  } catch {
    return 'cards'
  }
}

function Startup({ close }: { close: () => void }) {
  const servers = useAppStore((s) => s.servers)
  const { preferred, select, error } = useStartupPreference()
  function save(target: StartupTarget | null) {
    select(target)
    if (!useStartupPreference.getState().error) close()
  }
  return (
    <Modal title="When Sideband starts" close={close} kind="home-launch">
      <p>
        On this computer only. Choosing an account connects you automatically with voice off. Manual
        defaults stay the same.
      </p>
      <button className="home-choice" aria-pressed={!preferred} onClick={() => save(null)}>
        <House size={20} />
        Show Home{!preferred && <Check size={18} />}
      </button>
      {servers.map((server, index) =>
        server.profileSelection?.memberships.map((member) => {
          const target = { serverId: server.id, profileId: member.profileId, userId: member.userId }
          const chosen = sameTarget(preferred, target)
          return (
            <button
              className="home-choice"
              key={JSON.stringify(target)}
              aria-pressed={chosen}
              onClick={() => save(target)}
            >
              <Identity server={server} index={index} />
              <Member member={member} />
              {chosen && <Check size={18} />}
            </button>
          )
        }),
      )}
      {error && <p role="alert">{error}</p>}
      <footer>
        <button className="button secondary" onClick={close}>
          Cancel
        </button>
      </footer>
    </Modal>
  )
}

function Entry({
  server,
  index,
  cards,
  startup,
  announce,
}: {
  server: ServerSummary
  index: number
  cards: boolean
  startup: () => void
  announce: (message: string) => void
}) {
  const controls = useServerActions({ server, index, startup, announce })
  const live = server.status.kind === 'connected'
  const id = server.id
  const profile = server.connectedProfileId
  useEffect(() => {
    if (live && !useVoiceStore.getState().views[id]) void refreshVoice(id)
  }, [live, id, profile])
  return (
    <article aria-label={serverName(server)}>
      {cards && <Cover server={server} index={index} key={profile} />}
      <Identity server={server} index={index} />
      {controls.status}
      <div className="home-default-field">
        {cards && <span>Default profile</span>}
        {controls.field}
      </div>
      {controls.action}
      {controls.more}
      {controls.overlays}
      {server.status.kind === 'failed' && (
        <p role="alert" className="form-error">
          {server.status.message}
        </p>
      )}
      <ServerNotices server={server.id} />
    </article>
  )
}

let savedScroll = 0
export function ServerDirectory() {
  const servers = useAppStore((s) => s.servers)
  const preferred = useStartupPreference((s) => s.preferred)
  const [layout, setLayout] = useState(readLayout)
  const [error, setError] = useState('')
  const [notice, setNotice] = useState('')
  const [modal, setModal] = useState<'profiles' | 'startup' | 'join' | 'restore'>()
  const scroller = useRef<HTMLElement>(null)
  const cards = layout === 'cards'
  const target = servers.find((s) => s.id === preferred?.serverId)
  const start = preferred && target && membership(target, preferred)
  useLayoutEffect(() => {
    const el = scroller.current!
    el.scrollTop = savedScroll
    return () => {
      savedScroll = el.scrollTop
    }
  }, [])
  useEffect(() => {
    if (!returnedFromStats()) return
    // The toolbar or the heading has the button, depending on the width.
    for (const button of scroller.current!.querySelectorAll<HTMLElement>('[data-stats]'))
      button.focus({ preventScroll: true })
  }, [])
  const { openStats } = useAppStore.getState()
  function change(layout: Layout) {
    setLayout(layout)
    try {
      localStorage.setItem(layoutKey, layout)
      setError('')
    } catch {
      setError('Couldn’t save the layout on this computer.')
    }
  }
  const add = (
    <button
      className="button primary"
      onClick={(e) => {
        e.currentTarget.focus()
        useAppStore.getState().setConnectOpen(true)
      }}
    >
      <Plus size={18} />
      Add server
    </button>
  )
  return (
    <main className="server-directory" ref={scroller}>
      {servers.length === 0 ? (
        <div className="home-empty">
          <img className="home-cover" src={welcome} alt="" />
          <div>
            <h1>Welcome to Sideband</h1>
            <button
              className="home-choice-start"
              aria-label="Join a server"
              onClick={() => useAppStore.getState().setConnectOpen(true)}
            >
              <Plus size={20} />
              <span>
                <strong>Join a server</strong>Start with an invitation or a server address.
              </span>
              <ChevronRight size={18} />
            </button>
            <button
              className="home-choice-start"
              aria-label="I already use Sideband"
              onClick={() => setModal('join')}
            >
              <Monitor size={20} />
              <span>
                <strong>I already use Sideband</strong>Bring your profile and servers from another
                computer.
              </span>
              <ChevronRight size={18} />
            </button>
            <footer>
              Lost access to your other computer?
              <button className="home-link" onClick={() => setModal('restore')}>
                Restore from backup
              </button>
            </footer>
          </div>
        </div>
      ) : (
        <>
          <header className="home-toolbar">
            <div>
              <House size={20} />
              Home
              <button data-stats onClick={openStats}>
                <StatsIcon />
                Your stats
              </button>
              <button onClick={() => setModal('profiles')}>
                <Users size={20} />
                Your profiles
              </button>
            </div>
          </header>
          <div className="home-content">
            <header className="home-heading">
              <div>
                <h1>Your servers</h1>
                <p>
                  {servers.length} saved{'  ·  '}
                  {servers.filter((s) => s.status.kind === 'connected').length} connected
                </p>
              </div>
              <button
                className="home-stats"
                data-stats
                aria-label="Your stats"
                title="Your stats"
                onClick={openStats}
              >
                <StatsIcon />
              </button>
              <div role="group" aria-label="Layout">
                <button
                  aria-label="Compact list"
                  title="Compact list"
                  aria-pressed={!cards}
                  onClick={() => change('list')}
                >
                  <List size={18} />
                </button>
                <button
                  aria-label="Server cards"
                  title="Server cards"
                  aria-pressed={cards}
                  onClick={() => change('cards')}
                >
                  <LayoutGrid size={18} />
                </button>
              </div>
              {add}
            </header>
            <ReviewOffer />
            {error && <p role="alert">{error}</p>}
            <p className="sr-only" role="status">
              {notice}
            </p>
            <div className={cards ? 'home-cards' : 'home-list'}>
              {!cards && (
                <div className="home-columns" aria-hidden="true">
                  <span>Server</span>
                  <span>Connection</span>
                  <span>Default profile</span>
                </div>
              )}
              {servers.map((server, index) => (
                <Entry
                  key={server.id}
                  server={server}
                  index={index}
                  cards={cards}
                  startup={() => setModal('startup')}
                  announce={setNotice}
                />
              ))}
            </div>
            <div className="home-startup">
              <Monitor size={20} />
              <strong>On startup</strong>
              <span>
                {target && start
                  ? 'Connect to ' + serverName(target) + ' as ' + handle(start)
                  : 'Show Home on this computer'}
              </span>
              <button onClick={() => setModal('startup')}>Change…</button>
            </div>
          </div>
        </>
      )}
      {(modal === 'join' || modal === 'restore') && (
        <PairingDialog initial={modal} close={() => setModal(undefined)} />
      )}
      {modal === 'startup' && <Startup close={() => setModal(undefined)} />}
      {modal === 'profiles' && <HomeProfiles close={() => setModal(undefined)} />}
    </main>
  )
}
