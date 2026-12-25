import { accessConfirmation, validServerSettings } from './serverSettingsModel'
import { useEffect, useRef, useState } from 'react'
import type { ServerSettingsView } from '../../lib/generated/ServerSettingsView'
import type { ServerSettingsFields } from '../../lib/generated/ServerSettingsFields'
import { saveServerSettings, serverSettings, uploadServerIcon } from './serverSettingsApi'
import { errorText } from '../chat/api'
import { ReactionLimits } from './reactions/ReactionLimits'
import { SettingsConflict } from './SettingsConflict'
import { compareSettings, type SettingsKey, type StagedIcon } from './settingsMerge'
import { settingsConflict, useSettingsUpdates } from './useSettingsUpdates'
import { interrupted, interruption, sameValue, stillFailed, useWrite } from './useWrite'
import { AdminSurface } from '../settings/AdminSurface'
import { Registration, AccessConfirmation } from './Registration'
import './admin.css'
type Props = {
  server: string
  connected: boolean
  permitted: boolean
  close: () => void
  /** The server has reactions (#79): show their limits. */
  reactions?: boolean
}
type Change = { fields: ServerSettingsFields; password: boolean }
export function ServerSettings(props: Props) {
  return <SettingsPanel key={`${props.server}:${props.permitted}`} {...props} />
}
function SettingsPanel({ server, connected, permitted, close, reactions = false }: Props) {
  // Keep the write-only password out of snapshots and per-field comparisons.
  const [password, setPassword] = useState<string | null>(null)
  const [confirm, setConfirm] = useState(false)
  const registration = useRef<HTMLSelectElement>(null)
  const alive = useRef(false)
  const [snapshot, setSnapshot] = useState<ServerSettingsView | null>(null)
  const [fields, setFields] = useState<ServerSettingsFields | null>(null)
  const [icon, setIcon] = useState<StagedIcon | null>(null)
  const [choosing, setChoosing] = useState(false)
  const reading = useWrite<null>(connected)
  const { send, saving, lost, settle } = useWrite<Change>(connected)
  const busy = choosing || reading.saving || saving
  const [error, setError] = useState('')
  const [notice, setNotice] = useState('')
  const [discard, setDiscard] = useState<'close' | 'reload' | null>(null)
  const [savingLimits, setSavingLimits] = useState(false)
  const [reactionsDirty, setReactionsDirty] = useState(false)
  const [limits, setLimits] = useState({ waiting: false, told: false })
  // Reloading settings reads the reaction limits again too.
  const [reads, setReads] = useState(0)
  const allowed = connected && permitted
  const settingsDirty =
    password !== null ||
    !!icon ||
    JSON.stringify(fields) !== JSON.stringify(snapshot?.fields ?? null)
  const dirty = settingsDirty || reactionsDirty
  if (!connected && confirm) setConfirm(false)
  const { newer, apply, refresh, waiting, recheck } = useSettingsUpdates({
    server,
    kind: 'serverSettingsChanged',
    read: serverSettings,
    enabled: allowed,
    busy,
    dirty: settingsDirty,
    revision: snapshot?.fields.revision,
    revisionOf: (next) => next.fields.revision,
    loaded: (next) => {
      setSnapshot(next)
      setConfirm(false)
      setPassword(null)
      setFields(next.fields)
      setIcon(null)
      setError('')
      setNotice('')
    },
    failed: (error) => setError(errorText(error)),
    returned: (next) => {
      setError(stillFailed)
      if (!lost || !snapshot) return false
      settle()
      // The server never shows a password, so a save with one can't be confirmed.
      const revision = lost.fields.revision
      if (!lost.password && sameValue(lost.fields, { ...next.fields, revision })) {
        apply(next)
        setNotice('Server settings saved.')
        return true
      }
      if (next.fields.revision === revision) setError(interrupted.failed)
      return false
    },
  })
  const paused = !connected || waiting || !!lost
  useEffect(() => {
    alive.current = true
    return () => {
      alive.current = false
    }
  }, [])
  const reload = async () => {
    if (!allowed || busy) return
    setError('')
    setNotice('')
    try {
      const next = await reading.send(null, () => serverSettings(server))
      if (next && alive.current) {
        apply(next.answer)
        setReads((n) => n + 1)
        setDiscard(null)
      }
    } catch (e) {
      if (alive.current) setError(errorText(e))
    }
  }
  const requestClose = () => {
    if (busy) return
    if (dirty) setDiscard('close')
    else close()
  }
  const chooseIcon = async (file: File | undefined) => {
    if (!file || busy || !permitted || paused) return
    setError('')
    setNotice('')
    if (
      !['image/png', 'image/jpeg', 'image/webp'].includes(file.type) ||
      file.size === 0 ||
      file.size > 2 * 1024 * 1024
    ) {
      setError('Choose a PNG, JPEG or WebP image up to 2 MiB.')
      return
    }
    setChoosing(true)
    try {
      const preview = await new Promise<string>((resolve, reject) => {
        const reader = new FileReader()
        reader.onload = () => resolve(String(reader.result))
        reader.onerror = () => reject(new Error('Could not read the image.'))
        reader.readAsDataURL(file)
      })
      if (alive.current) setIcon({ preview, data: preview.slice(preview.indexOf(',') + 1) })
    } catch (e) {
      if (alive.current) setError(errorText(e))
    } finally {
      if (alive.current) setChoosing(false)
    }
  }
  const warning = fields && snapshot && accessConfirmation(snapshot.fields, fields)
  const needsPassword =
    fields?.serverPasswordRequired &&
    (!snapshot?.fields.serverPasswordRequired || password !== null)
  const passwordValid =
    !needsPassword || (!!password?.trim() && new TextEncoder().encode(password).length <= 256)
  const save = async (confirmed = false) => {
    if (!permitted || paused || busy || !fields || newer || !settingsDirty || !passwordValid) return
    if (warning && !confirmed) {
      setConfirm(true)
      return
    }
    setConfirm(false)
    const problem = validServerSettings(fields)
    if (problem) {
      setError(problem)
      return
    }
    setError('')
    setNotice('')
    try {
      const change: Change = {
        fields: { ...fields, name: fields.name.trim() },
        password: !!needsPassword,
      }
      const upload = async () => {
        const iconId = icon!.uploadedId ?? (await uploadServerIcon(server, icon!.data))
        return { ...change, fields: { ...change.fields, iconId } }
      }
      const reply = await send(
        change,
        ({ fields }) => {
          if (icon) setIcon({ ...icon, uploadedId: fields.iconId! })
          return saveServerSettings(
            server,
            fields,
            needsPassword ? (password ?? undefined) : undefined,
          )
        },
        icon ? upload : undefined,
      )
      if (!alive.current) return
      if (reply) {
        apply(reply.answer)
        setNotice('Server settings saved.')
        setDiscard(null)
      } else recheck()
    } catch (e) {
      if (!alive.current) return
      if (settingsConflict(e)) {
        setError('Server settings were not saved. Review changes before trying again.')
        refresh()
      } else setError(errorText(e))
    }
  }
  const preview =
    icon?.preview ?? (fields?.iconId === snapshot?.fields.iconId ? snapshot?.icon : null)
  return (
    <AdminSurface
      title="Server settings"
      className="admin-dialog server-settings"
      close={requestClose}
      busy={busy || savingLimits}
      dirty={dirty}
      waiting={paused || (reactionsDirty && limits.waiting)}
      told={!!newer || !!error || !!notice || limits.told}
    >
      {confirm && warning && !newer && (
        <AccessConfirmation
          warning={warning}
          cancel={() => setConfirm(false)}
          accept={() => void save(true)}
        />
      )}
      {!permitted && <p role="alert">Connect with Manage server permission to edit settings.</p>}
      {(lost || error) && <p role="alert">{lost ? interruption(connected) : error}</p>}
      {notice && <p role="status">{notice}</p>}
      {discard && (
        <section
          className="invite-confirm"
          role="alertdialog"
          aria-label="Discard unsaved settings"
        >
          <p>
            Discard your unsaved changes
            {discard === 'reload' ? ' and load the latest server settings' : ''}?
          </p>
          <button
            className="button primary danger"
            disabled={busy || paused}
            onClick={() => {
              if (discard === 'close') close()
              else void reload()
            }}
          >
            Discard changes
          </button>
          <button className="button secondary" disabled={busy} onClick={() => setDiscard(null)}>
            Keep editing
          </button>
        </section>
      )}
      {allowed && !fields && !error && <p role="status">Loading server settings…</p>}
      {allowed && !fields && error && (
        <button className="button secondary" onClick={() => void reload()}>
          Reload settings
        </button>
      )}
      {permitted && fields && (
        <form
          onSubmit={(e) => {
            e.preventDefault()
            void save()
          }}
        >
          <fieldset disabled={busy || !!discard} className="server-settings-fields">
            <label>
              Server name
              <input
                required
                value={fields.name}
                readOnly={paused}
                onChange={(e) => setFields({ ...fields, name: e.target.value })}
              />
            </label>
            <label>
              Description
              <textarea
                rows={4}
                value={fields.description}
                readOnly={paused}
                onChange={(e) => setFields({ ...fields, description: e.target.value })}
              />
              <small>{[...fields.description].length} / 2048 characters</small>
            </label>
            <section>
              <h3>Server icon</h3>
              <div className="server-icon-row">
                {preview ? (
                  <img className="server-icon-preview" src={preview} alt="Server icon preview" />
                ) : (
                  <span className="server-icon-placeholder">
                    {fields.iconId ? 'Saved icon' : 'No icon'}
                  </span>
                )}
                <label>
                  Choose icon
                  <input
                    type="file"
                    disabled={paused}
                    aria-describedby="server-icon-help"
                    accept="image/png,image/jpeg,image/webp"
                    onChange={(e) => {
                      void chooseIcon(e.target.files?.[0])
                      e.target.value = ''
                    }}
                  />
                </label>
                <button
                  type="button"
                  className="button secondary"
                  disabled={paused || (!icon && !fields.iconId)}
                  onClick={() => {
                    setIcon(null)
                    setFields({ ...fields, iconId: null })
                  }}
                >
                  Remove icon
                </button>
                <small id="server-icon-help">
                  PNG, JPEG or WebP. Up to 2 MiB and 4096 × 4096 pixels. Applied when you save.
                </small>
              </div>
              <label className="server-public-icon">
                <input
                  type="checkbox"
                  checked={fields.publicIcon}
                  disabled={paused}
                  onChange={(e) => setFields({ ...fields, publicIcon: e.target.checked })}
                />
                Show logo before people join
              </label>
              {snapshot?.iconWarning && <p role="note">{snapshot.iconWarning}</p>}
            </section>
            <label className="server-public-icon">
              <input
                type="checkbox"
                checked={fields.profileSync}
                disabled={paused}
                onChange={(e) => setFields({ ...fields, profileSync: e.target.checked })}
              />
              Offer profile sync to members
              <small>
                Members can choose this server to keep an encrypted copy of their profile.
              </small>
            </label>
            {snapshot && (
              <Registration
                fields={fields}
                update={setFields}
                initial={snapshot.fields}
                inputRef={registration}
                password={password}
                setPassword={setPassword}
                paused={paused}
              />
            )}
            {newer && password !== null && (
              <p role="alert">Review the latest settings before entering a new password.</p>
            )}
            {snapshot && newer && (
              <SettingsConflict<
                SettingsKey,
                { fields: ServerSettingsFields; icon: StagedIcon | null }
              >
                resource="server settings"
                change={newer.change}
                paused={paused}
                compare={(choices) => compareSettings(snapshot, fields, icon, newer, choices)}
                apply={(draft) => {
                  apply(newer)
                  setFields(draft.fields)
                  setIcon(draft.icon)
                  registration.current?.focus({ preventScroll: true })
                }}
              />
            )}
            <div className="server-settings-actions">
              <button
                type="button"
                className="button secondary"
                disabled={savingLimits || paused}
                onClick={() => (dirty ? setDiscard('reload') : void reload())}
              >
                Reload settings
              </button>
              <button
                className="button primary"
                disabled={paused || !settingsDirty || !!newer || !passwordValid}
              >
                {busy ? 'Saving…' : 'Save settings'}
              </button>
            </div>
          </fieldset>
        </form>
      )}
      {permitted && fields && reactions && (
        <ReactionLimits
          key={reads}
          server={server}
          connected={connected}
          disabled={busy || !!discard}
          onDirty={setReactionsDirty}
          onSaving={setSavingLimits}
          onReturn={setLimits}
        />
      )}
      {snapshot && (
        <section className="server-identity">
          <h3>Server identity</h3>
          <dl>
            <dt>Version</dt>
            <dd>{snapshot.version || 'Unavailable'}</dd>
            <dt>Approved TLS fingerprint</dt>
            <dd>
              <code>{snapshot.fingerprint || 'Unavailable'}</code>
            </dd>
          </dl>
          <p>
            This is the certificate identity approved on this computer. Names and icons do not
            change that trust.
          </p>
          <small>
            Connected members see name and icon changes immediately. Your local server label stays
            the same.
          </small>
        </section>
      )}
    </AdminSurface>
  )
}
