import { MemberPicture } from './MemberPicture'
import { MemberTimeout } from './MemberTimeout'
import { openDm } from '../dm/api'
import { isOwnDm } from '../dm/model'
import { errorText } from '../chat/api'
import { useLayoutEffect, useRef, useState } from 'react'
import type { MemberView } from '../../lib/generated/MemberView'
import type { ServerView } from '../../lib/generated/ServerView'
import { memberAction, voiceControl } from '../voice/api'
import { runVoice, showVoiceError, useVoiceStore, waitingJoin } from '../voice/store'
import { ActivityDetails } from '../activity/ActivityDetails'
import { MemberVolume } from './MemberVolume'

export function MemberMenu({
  server,
  member,
  view,
  close,
  connected,
  serverName,
  timedOut,
}: {
  server: string
  member: MemberView
  view: ServerView
  close: () => void
  connected: boolean
  serverName: string
  timedOut: boolean
}) {
  const modal = useRef<HTMLDialogElement>(null)
  const pending = useVoiceStore((s) => s.busy || !!waitingJoin(s))
  const [dmBusy, setDmBusy] = useState(false)
  const [dmError, setDmError] = useState('')
  const busy = pending || dmBusy || !connected
  const active = useVoiceStore((s) => s.active)
  const call = active?.serverId === server ? active : null
  const [confirm, setConfirm] = useState<'kick' | 'ban' | null>(null)
  const [reason, setReason] = useState('')
  const [copied, setCopied] = useState(false)
  const own = member.id === view.ownUserId
  const name = member.displayName || member.username
  // A timeout leaves existing conversations open. Every DM includes you, so
  // your own is the one nobody else is in.
  const canMessage =
    !timedOut ||
    view.directMessages.some((dm) =>
      own ? isOwnDm(dm, member.id) : dm.kind === 4 && dm.memberIds.includes(member.id),
    )
  const inVoice = view.participants.some((p) => p.userId === member.id)
  const serverMuted = view.participants.some((p) => p.userId === member.id && p.serverMuted)
  useLayoutEffect(() => {
    const previous = document.activeElement as HTMLElement | null
    const roster = previous?.closest<HTMLElement>('.workspace-panel')
    const dialog = modal.current
    dialog?.showModal()
    return () => {
      dialog?.close()
      // A live role change can remount the row under a different heading.
      let target = previous
      if (!target?.isConnected && roster?.isConnected && !roster.hidden) {
        target =
          (previous?.id && document.getElementById(previous.id)) ||
          roster.querySelector<HTMLButtonElement>('[aria-label="Close members"]')
      }
      if (target?.isConnected) target.focus({ preventScroll: true })
    }
  }, [])
  function act(
    action: string,
    failed: string,
    options: { enabled?: boolean; reason?: string } = {},
  ) {
    void runVoice(
      () =>
        memberAction({
          serverId: server,
          userId: member.id,
          action,
          enabled: options.enabled ?? null,
          volume: null,
          channelId: null,
          reason: options.reason ?? null,
        }),
      failed,
      { server },
    )
  }
  return (
    <dialog
      ref={modal}
      className="connect-dialog onboarding-dialog member-menu"
      onKeyDown={(event) => {
        if (event.key !== 'Tab') return
        const controls = Array.from(
          event.currentTarget.querySelectorAll<HTMLElement>('button, input, select, textarea'),
        ).filter((element) => !element.matches(':disabled') && element.getClientRects().length > 0)
        if (!controls.length) return
        event.preventDefault()
        const index = controls.indexOf(document.activeElement as HTMLElement)
        const next =
          index < 0
            ? event.shiftKey
              ? controls.length - 1
              : 0
            : (index + (event.shiftKey ? -1 : 1) + controls.length) % controls.length
        controls[next]?.focus()
      }}
      onCancel={(e) => {
        e.preventDefault()
        if (!dmBusy) close()
      }}
      aria-labelledby="member-menu-title"
    >
      <header>
        <MemberPicture
          server={server}
          user={member.id}
          name={name}
          username={member.username}
          avatar={member.avatarId ?? null}
        />
        <div>
          <h2 id="member-menu-title">{name}</h2>
          <p>@{member.username}</p>
        </div>
        <button aria-label="Close member actions" className="icon-button" onClick={close}>
          ×
        </button>
      </header>
      <div className="member-menu-body">
        <p className="member-role-summary">
          {[member.roleName, ...(member.otherRoles ?? [])].join(', ')} ·{' '}
          {!connected ? 'Disconnected' : inVoice ? 'In voice' : member.presence}
        </p>
        <ActivityDetails server={server} member={member} />
        <div className="field-row">
          <button
            className="button secondary"
            onClick={() => {
              void navigator.clipboard
                .writeText(member.id)
                .then(() => setCopied(true))
                .catch(() => showVoiceError('Couldn’t copy the user ID.'))
            }}
          >
            {copied ? 'User ID copied' : 'Copy user ID'}
          </button>
          <button
            className="button secondary"
            disabled={busy || !canMessage}
            onClick={() => {
              setDmBusy(true)
              setDmError('')
              void openDm(server, member.id)
                .then(close)
                .catch((e) => setDmError(errorText(e)))
                .finally(() => setDmBusy(false))
            }}
          >
            {dmBusy ? 'Opening…' : own ? 'Message yourself' : 'Message'}
          </button>
        </div>
        {dmError && <p role="alert">{dmError}</p>}
        {own ? (
          <div className="field-row">
            <button
              className="button secondary"
              disabled={busy || active?.serverId !== server}
              onClick={() =>
                void runVoice(
                  () => voiceControl('mute', !active?.muted),
                  active?.muted ? 'Couldn’t unmute' : 'Couldn’t mute',
                )
              }
            >
              {active?.muted ? 'Unmute yourself' : 'Mute yourself'}
            </button>
            <button
              className="button secondary"
              disabled={busy || active?.serverId !== server}
              onClick={() =>
                void runVoice(
                  () => voiceControl('deafen', !active?.deafened),
                  active?.deafened ? 'Couldn’t undeafen' : 'Couldn’t deafen',
                )
              }
            >
              {active?.deafened ? 'Undeafen yourself' : 'Deafen yourself'}
            </button>
          </div>
        ) : (
          <>
            <MemberVolume
              key={JSON.stringify([
                server,
                member.id,
                view.ownUserId,
                call?.channelId,
                call?.playbackSession,
                connected,
                call?.ready,
              ])}
              call={connected ? call : null}
              member={member}
              connected={connected}
              busy={busy}
            />
            <button
              className="button secondary"
              disabled={busy || !member.canMute || !inVoice}
              title={!member.canMute ? 'Requires MUTE_MEMBERS and a higher role' : undefined}
              onClick={() =>
                act(
                  'serverMute',
                  serverMuted
                    ? `Couldn’t remove the server mute from ${name}`
                    : `Couldn’t server mute ${name}`,
                  { enabled: !serverMuted },
                )
              }
            >
              {serverMuted ? 'Remove server mute' : 'Server mute'}
            </button>
            {!member.canMute && inVoice && (
              <p className="member-mute-reason">
                {member.rolePosition >
                (view.members.find((m) => m.id === view.ownUserId)?.rolePosition ?? Infinity)
                  ? `${name} has a higher role than you.`
                  : 'Server mute requires permission and a higher role.'}
              </p>
            )}
            {member.canTimeout && connected && (
              <MemberTimeout
                server={server}
                own={view.ownUserId}
                member={member}
                serverName={serverName}
                busy={busy}
              />
            )}
            <div className="field-row">
              <button
                className="button secondary"
                disabled={busy || !member.canKick}
                title="Requires KICK_MEMBERS and a higher role"
                onClick={() => setConfirm('kick')}
              >
                Kick…
              </button>
              <button
                className="button secondary"
                disabled={busy || !member.canBan}
                title="Requires BAN_MEMBERS and a higher role"
                onClick={() => setConfirm('ban')}
              >
                Ban…
              </button>
            </div>
          </>
        )}
        {confirm && (
          <section aria-label="Confirm moderation">
            <p>
              {confirm === 'ban' ? 'Permanently ban' : 'Disconnect'} @{member.username} from this
              server?
            </p>
            <label>
              Reason
              <input value={reason} maxLength={512} onChange={(e) => setReason(e.target.value)} />
            </label>
            <div className="dialog-actions">
              <button className="button secondary" onClick={() => setConfirm(null)}>
                Cancel
              </button>
              <button
                className="button primary danger"
                disabled={busy}
                onClick={() => {
                  act(confirm, `Couldn’t ${confirm} ${name}`, { reason })
                  setConfirm(null)
                }}
              >
                Confirm {confirm}
              </button>
            </div>
          </section>
        )}
      </div>
    </dialog>
  )
}
