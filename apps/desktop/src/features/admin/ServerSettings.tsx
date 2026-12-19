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
export function ServerSettings(props: Props) {
  return <SettingsPanel key={`${props.server}:${props.connected}:${props.permitted}`} {...props} />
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
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [notice, setNotice] = useState('')
  const [discard, setDiscard] = useState<'close' | 'reload' | null>(null)
  const [savingLimits, setSavingLimits] = useState(false)
  const [reactionsDirty, setReactionsDirty] = useState(false)
  // Reloading settings reads the reaction limits again too.
  const [reads, setReads] = useState(0)
  const allowed = connected && permitted
  const settingsDirty =
    password !== null ||
    !!icon ||
    JSON.stringify(fields) !== JSON.stringify(snapshot?.fields ?? null)
  const dirty = settingsDirty || reactionsDirty
  const { newer, apply, refresh } = useSettingsUpdates({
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
  })
  useEffect(() => {
    alive.current = true
    return () => {
      alive.current = false
    }
  }, [])
  const reload = async () => {
    if (!allowed || busy) return
    setBusy(true)
    setError('')
    setNotice('')
    try {
      const next = await serverSettings(server)
      if (alive.current) {
        apply(next)
        setReads((n) => n + 1)
        setDiscard(null)
      }
    } catch (e) {
      if (alive.current) setError(errorText(e))
    } finally {
      if (alive.current) setBusy(false)
    }
  }
  const requestClose = () => {
    if (busy) return
    if (dirty) setDiscard('close')
    else close()
  }
  const chooseIcon = async (file: File | undefined) => {
    if (!file || busy || !allowed) return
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
    setBusy(true)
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
      if (alive.current) setBusy(false)
    }
  }
  const warning = fields && snapshot && accessConfirmation(snapshot.fields, fields)
  const needsPassword =
    fields?.serverPasswordRequired &&
    (!snapshot?.fields.serverPasswordRequired || password !== null)
  const passwordValid =
    !needsPassword || (!!password?.trim() && new TextEncoder().encode(password).length <= 256)
  const save = async (confirmed = false) => {
    if (!allowed || busy || !fields || newer || !settingsDirty || !passwordValid) return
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
    setBusy(true)
    setError('')
    setNotice('')
    try {
      let next = { ...fields, name: fields.name.trim() }
      if (icon) {
        const iconId = icon.uploadedId ?? (await uploadServerIcon(server, icon.data))
        if (!alive.current) return
        next = { ...next, iconId }
        setIcon({ ...icon, uploadedId: iconId })
      }
      const result = await saveServerSettings(
        server,
        next,
        needsPassword ? (password ?? undefined) : undefined,
      )
      if (alive.current) {
        apply(result)
        setNotice('Server settings saved.')
        setDiscard(null)
      }
    } catch (e) {
      if (!alive.current) return
      if (settingsConflict(e)) {
        setError('Server settings were not saved. Review changes before trying again.')
        refresh()
      } else setError(errorText(e))
    } finally {
      if (alive.current) setBusy(false)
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
    >
      {confirm && warning && !newer && (
        <AccessConfirmation
          warning={warning}
          cancel={() => setConfirm(false)}
          accept={() => void save(true)}
        />
      )}
      {!allowed && <p role="alert">Connect with Manage server permission to edit settings.</p>}
      {error && <p role="alert">{error}</p>}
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
            disabled={busy}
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
      {allowed && fields && (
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
                onChange={(e) => setFields({ ...fields, name: e.target.value })}
              />
            </label>
            <label>
              Description
              <textarea
                rows={4}
                value={fields.description}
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
                  disabled={!icon && !fields.iconId}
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
                disabled={savingLimits}
                onClick={() => (dirty ? setDiscard('reload') : void reload())}
              >
                Reload settings
              </button>
              <button
                className="button primary"
                disabled={!settingsDirty || !!newer || !passwordValid}
              >
                {busy ? 'Saving…' : 'Save settings'}
              </button>
            </div>
          </fieldset>
        </form>
      )}
      {allowed && fields && reactions && (
        <ReactionLimits
          key={reads}
          server={server}
          disabled={busy || !!discard}
          onDirty={setReactionsDirty}
          onSaving={setSavingLimits}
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
