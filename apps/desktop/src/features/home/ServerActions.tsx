import { useState } from 'react'
import { ArrowRight, Check, CircleHelp, MoreHorizontal } from 'lucide-react'
import type { ApiError, ServerSummary } from '../../lib/bindings'
import type { SavedMembership } from '../../lib/generated/SavedMembership'
import { serverName } from '../../lib/serverName'
import { connect, disconnect, removeServer } from '../../lib/api'
import { refreshServers, useAppStore } from '../../store/app-store'
import { setServerDefault, getServerProfiles } from '../onboarding/server-profile-api'
import { RenameServerDialog } from '../onboarding/RenameServerDialog'
import { friendlyError } from '../onboarding/validation'
import { ServerPasswordDialog } from '../onboarding/ServerPasswordDialog'
import {
  passwordProblem,
  type PasswordInput,
  type PasswordProblem,
} from '../onboarding/serverPassword'
import { serverStop, type ServerStop } from '../onboarding/server-check'
import { ConnectionStopped } from '../onboarding/ServerChecks'
import { recoveryIntent } from '../onboarding/joinFlow'
import { forgetServerView, refreshVoice } from '../voice/store'
import { HomeProfiles } from './HomeProfiles'
import { account, handle } from './accounts'
import { DefaultField, Identity, Member, Modal, Status } from './HomeControls'

type Surface =
  'manage' | 'default' | 'visit' | 'pickSwitch' | 'switch' | 'remove' | 'rename' | 'create'
type Target = { member?: SavedMembership; revision?: string; switching?: boolean }
type Props = {
  server: ServerSummary
  index: number
  startup: () => void
  announce: (text: string) => void
  onEnter?: () => void
}

export function useServerActions({ server, index, startup, announce, onEnter }: Props) {
  const { id, profileSelection: selection, status } = server
  const name = serverName(server)
  const { memberships, preferred, current, single, prompt } = account(server)
  const connected = status.kind === 'connected'
  const offline = status.kind === 'disconnected' || status.kind === 'failed'
  const [surface, setSurface] = useState<Surface>()
  const [anchor, setAnchor] = useState<HTMLButtonElement>()
  const [next, setNext] = useState<SavedMembership>()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [stopped, setStopped] = useState<ServerStop>()
  const [challenge, setChallenge] = useState<{ target: Target; problem: PasswordProblem }>()
  function stillHome() {
    const app = useAppStore.getState()
    return !app.selectedServerId && !app.connectOpen && app.servers.some((s) => s.id === id)
  }
  const open = useAppStore((s) => s.setConnectOpen)
  function show(next?: Surface) {
    setError('')
    setSurface(next)
  }
  function close() {
    show()
  }
  async function run(action: () => Promise<void>) {
    if (busy) return
    setBusy(true)
    setError('')
    try {
      await action()
    } catch (e) {
      setError(friendlyError(e))
    } finally {
      setBusy(false)
    }
  }
  function other() {
    const choices = memberships.filter((m) => m.profileId !== server.connectedProfileId)
    if (choices.length === 1) {
      setNext(choices[0])
      show('switch')
    } else show('pickSwitch')
  }
  function chooseDefault(el: HTMLButtonElement) {
    if (!memberships.length && !selection?.unavailable) {
      open(true, server)
      return
    }
    setAnchor(surface === 'manage' ? undefined : el)
    show('default')
  }
  function saveDefault(member?: SavedMembership) {
    if (!selection) return
    void run(async () => {
      await setServerDefault(id, member?.profileId ?? null, selection.revision)
      await refreshServers()
      close()
      announce(name + ' default changed to ' + (member?.name ?? 'Ask each time') + '.')
    })
  }
  function enter(target: Target, password?: PasswordInput) {
    const { member, switching, revision } = target
    void run(async () => {
      let result
      try {
        result = await connect(
          {
            host: server.host,
            port: server.port,
            httpsPort: server.httpsPort,
            mode: member || server.profileUsername ? 'linkedProfile' : 'saved',
            username: '',
            inviteCode: '',
            ...password,
            ...(member && { profileId: member.profileId }),
            ...(revision && { defaultRevision: revision }),
          },
          member ? { expectedUserId: member.userId } : undefined,
        )
      } catch (e) {
        const failure = e as Partial<ApiError>
        const problem = passwordProblem(failure?.code, !!password)
        if (problem && member) {
          setChallenge({ target, problem })
          return
        }
        setChallenge(undefined)
        const stop = serverStop(failure)
        if (stop) {
          setStopped(stop)
          return
        }
        if (!switching && (failure?.fingerprint || recoveryIntent(failure?.code) || problem)) {
          close()
          if (onEnter || stillHome()) {
            onEnter?.()
            open(true, server, !!failure?.fingerprint, recoveryIntent(failure?.code) ?? undefined)
          }
          return
        }
        throw e
      }
      setChallenge(undefined)
      forgetServerView(id)
      useAppStore.getState().applyReconnectResult(result)
      await refreshServers()
      await refreshVoice(id)
      close()
      onEnter?.()
      announce('Connected to ' + name + (member ? ' as ' + handle(member) : '') + '.')
    })
  }
  function launch() {
    if (connected) {
      useAppStore.getState().selectServer(id)
      return
    }
    if (!offline) return
    if (selection?.conflict || selection?.unavailable || (selection?.defaultId && !preferred)) {
      close()
      open(true, server, false, 'pick')
      return
    }
    if (selection && !memberships.length) {
      close()
      open(true, server)
      return
    }
    if (memberships.length > 1 && !preferred) {
      show('visit')
      return
    }
    enter({ member: preferred, revision: selection?.defaultId ? selection.revision : undefined })
  }
  function join() {
    void run(async () => {
      const choices = await getServerProfiles(server)
      if (!stillHome()) return
      if (choices.profiles.every((p) => p.username)) {
        show('create')
        return
      }
      close()
      open(true, server, false, 'join')
    })
  }
  function end(remove = false) {
    void run(async () => {
      if (remove) await removeServer(id, true)
      else await disconnect(id)
      forgetServerView(id)
      await refreshServers()
      close()
      announce(name + (remove ? ' removed from this computer.' : ' disconnected.'))
    })
  }
  const field = <DefaultField server={server} open={chooseDefault} />
  const title = {
    manage: 'Manage server',
    default: 'Default for ' + name,
    visit: 'Connect to ' + name,
    pickSwitch: 'Switch on ' + name,
    switch: 'Switch on ' + name + '?',
    remove: 'Remove ' + name + '?',
    rename: 'Rename',
    create: 'Create profile',
  }
  const errorLabel = error && (
    <p role="alert" className="form-error">
      {error}
    </p>
  )
  const active =
    next && memberships.find((m) => m.profileId === next.profileId && m.userId === next.userId)
  const cancel = (
    <button className="button secondary" data-focus disabled={busy} onClick={close}>
      Cancel
    </button>
  )
  const actions = [
    { title: offline ? 'Connect' : 'Disconnect', select: offline ? launch : () => end() },
    { title: 'Join with another profile…', select: join },
    {
      title: 'Connect on startup…',
      select: () => {
        close()
        startup()
      },
    },
    { title: 'Rename on this computer…', select: () => show('rename') },
    { title: 'Remove from this computer…', select: () => show('remove') },
  ]
  const dialog =
    surface === 'rename' ? (
      <RenameServerDialog server={server} localOnly close={close} />
    ) : surface === 'create' ? (
      <HomeProfiles create close={close} />
    ) : (
      surface && (
        <Modal
          key={surface}
          title={title[surface]}
          close={close}
          busy={busy}
          kind={'home-' + surface}
          anchor={surface === 'default' ? anchor : undefined}
        >
          {surface === 'manage' && (
            <>
              <Identity server={server} index={index} />
              <Status server={server} onSwitch={other} detail />
              <h3>Default profile</h3>
              {field}
              <p>
                {single
                  ? 'The only profile with an account here.'
                  : 'Applies next time on paired devices.'}
              </p>
              <div className="home-actions">
                {actions.map(({ title, select }) => (
                  <button key={title} disabled={busy} onClick={select}>
                    {title}
                    <ArrowRight size={18} />
                  </button>
                ))}
              </div>
              {offline && (
                <button
                  className="home-link"
                  onClick={() => useAppStore.getState().selectServer(id)}
                >
                  Sign-in options and connection details
                </button>
              )}
            </>
          )}
          {(surface === 'default' || surface === 'visit' || surface === 'pickSwitch') && (
            <>
              <p>
                {surface === 'default'
                  ? selection?.conflict
                    ? 'Paired devices chose different profiles. Choose a default or ask each time.'
                    : selection?.unavailable
                      ? 'Your remembered profile is unavailable here. Choose another or ask each time.'
                      : (connected && current
                          ? 'You’ll stay connected as ' + handle(current) + '. '
                          : '') + 'This applies next time on paired devices.'
                  : surface === 'visit'
                    ? 'Choose a profile for this visit. We’ll ask again next time.'
                    : 'Choose the account you want to switch to.'}
              </p>
              <div className="home-choices">
                {memberships
                  .filter(
                    (m) => surface !== 'pickSwitch' || m.profileId !== server.connectedProfileId,
                  )
                  .map((m, i) => {
                    const selected = surface === 'default' && m.profileId === selection?.defaultId
                    return (
                      <button
                        className="home-choice"
                        key={m.profileId}
                        disabled={busy}
                        data-focus={i === 0 ? true : undefined}
                        aria-pressed={surface === 'default' ? selected : undefined}
                        onClick={() => {
                          if (surface === 'default') saveDefault(m)
                          else if (surface === 'visit') enter({ member: m })
                          else {
                            setNext(m)
                            show('switch')
                          }
                        }}
                      >
                        <Member member={m} />
                        {selected ? (
                          <Check size={18} />
                        ) : (
                          surface !== 'default' && <ArrowRight size={18} />
                        )}
                      </button>
                    )
                  })}
                {surface === 'default' && (
                  <button
                    className="home-choice"
                    disabled={busy}
                    aria-pressed={prompt === 'Ask each time' && !preferred}
                    onClick={() => saveDefault()}
                  >
                    <CircleHelp size={20} />
                    Ask each time{prompt === 'Ask each time' && !preferred && <Check size={18} />}
                  </button>
                )}
              </div>
              {surface !== 'default' && <footer>{cancel}</footer>}
            </>
          )}
          {surface === 'switch' && next && (
            <>
              <div className="home-transfer">
                From {current ? <Member member={current} /> : 'Current session'}
              </div>
              <div className="home-transfer">
                To <Member member={next} />
              </div>
              <p>
                Your drafts stay with {current ? handle(current) : 'the current account'}. Voice and
                any screen share on this server will end. Your other servers stay connected.
              </p>
              <p>
                Default stays{' '}
                <strong>{preferred ? preferred.name + ' ' + handle(preferred) : prompt}</strong>
              </p>
              <footer>
                {cancel}
                <button
                  className="button primary"
                  disabled={
                    busy || !connected || !active || next.profileId === server.connectedProfileId
                  }
                  onClick={() => enter({ member: next, switching: true })}
                >
                  Switch to {handle(next)}
                </button>
              </footer>
            </>
          )}
          {surface === 'remove' && (
            <>
              <p>
                {offline ? 'Remove' : 'Disconnect and remove'} {name} from Home on this computer?
              </p>
              <p>Your accounts stay on the server. Your other servers stay connected.</p>
              <footer>
                {cancel}
                <button className="button primary" disabled={busy} onClick={() => end(true)}>
                  Remove server
                </button>
              </footer>
            </>
          )}
          {errorLabel}
        </Modal>
      )
    )
  return {
    connectAs(member: SavedMembership) {
      if (connected && member.profileId !== server.connectedProfileId) {
        setNext(member)
        show('switch')
      } else if (connected) onEnter?.()
      else if (offline) enter({ member })
    },
    busy,
    field,
    status: <Status server={server} onSwitch={other} />,
    more: (
      <button
        className="icon-button home-more"
        aria-label={'Manage ' + name}
        onClick={() => show('manage')}
      >
        <MoreHorizontal size={20} />
      </button>
    ),
    action: (
      <button
        className="button secondary home-open"
        disabled={busy || (!offline && !connected)}
        onClick={launch}
      >
        {busy ? 'Working…' : connected ? 'Open' : 'Connect'}
      </button>
    ),
    overlays: (
      <div className="home-overlays">
        {dialog}
        {!surface && error && (
          <>
            {errorLabel}
            <button
              className="home-link"
              onClick={() => {
                if (offline) {
                  onEnter?.()
                  open(true, server)
                } else show('manage')
              }}
            >
              {offline ? 'Sign-in options' : 'Manage server'}
            </button>
          </>
        )}
        {stopped && (
          <ConnectionStopped
            reason={stopped}
            address={server.host}
            close={() => setStopped(undefined)}
          />
        )}
        {challenge?.target.member && (
          <ServerPasswordDialog
            target={server}
            server={name}
            pending={busy}
            problem={challenge.problem}
            profile={challenge.target.member.name}
            username={challenge.target.member.username}
            saved={{ serverId: id, profileId: challenge.target.member.profileId }}
            back={() => setChallenge(undefined)}
            submit={(input) => enter(challenge.target, input)}
          />
        )}
      </div>
    ),
  }
}
